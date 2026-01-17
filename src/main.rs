#![deny(clippy::pedantic)]
use std::{env, net::Ipv4Addr, process};

use futures::future;
use poem::{
    Route, Server,
    endpoint::{EmbeddedFileEndpoint, EmbeddedFilesEndpoint},
    get, handler,
    listener::TcpListener,
    web::{Json, Query},
};
use reqwest::{Client, Response};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::OnceCell;

#[derive(Serialize)]
struct Comment {
    author: String,
    body_html: String,
    created_utc: f64,
    id: String,
    replies: Vec<Comment>,
    score: i64,
}

#[derive(RustEmbed)]
#[folder = "public"]
struct Files;

#[derive(Deserialize)]
struct GetCommentsQueryParams {
    thread_ids: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[serde(tag = "type")]
enum GetCommentsResponse {
    Error {
        thread_id: String,
    },
    Success {
        comments: Vec<Comment>,
        thread_id: String,
        title: String,
    },
}

static CLIENT: OnceCell<Client> = OnceCell::const_new();

#[tokio::main]
async fn main() {
    let app = Route::new()
        .at("/*", EmbeddedFilesEndpoint::<Files>::new())
        .at(
            "/comments",
            EmbeddedFileEndpoint::<Files>::new("index.html"),
        )
        .at("/api/comments", get(get_comments));

    let port = env::var("PORT")
        .ok()
        .and_then(|port| port.parse::<u16>().ok())
        .unwrap_or(1024);
    let addr = (Ipv4Addr::UNSPECIFIED, port);
    let listener = TcpListener::bind(&addr);
    let server = Server::new(listener);
    if let Err(err) = server.run(app).await {
        eprintln!("Failed to start server: {err}");
        process::exit(1);
    }
}

#[handler]
async fn get_comments(
    Query(params): Query<GetCommentsQueryParams>,
) -> Json<Vec<GetCommentsResponse>> {
    let client = CLIENT.get_or_init(|| async {
        Client::builder()
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36")
            .build()
            .unwrap()
    }).await;
    let futures = params.thread_ids.split(',').map(|thread_id| async move {
        let url = format!("https://www.reddit.com/comments/{thread_id}.json?limit=100&sort=new");
        let res = client.get(url).send().await;
        let thread_id = thread_id.to_owned();
        match res {
            Ok(res) => transform_response(thread_id, res).await,
            Err(_) => GetCommentsResponse::Error { thread_id },
        }
    });
    let responses = future::join_all(futures).await;
    Json(responses)
}

async fn transform_response(thread_id: String, res: Response) -> GetCommentsResponse {
    if !res.status().is_success() {
        return GetCommentsResponse::Error { thread_id };
    }

    let Ok(data) = res.json::<Value>().await else {
        return GetCommentsResponse::Error { thread_id };
    };

    let comments = data[1]["data"]["children"]
        .as_array()
        .map(|comments| parse_comments(comments));
    let title = data[0]["data"]["children"][0]["data"]["title"]
        .as_str()
        .map(String::from);

    if let Some(comments) = comments
        && let Some(title) = title
    {
        GetCommentsResponse::Success {
            comments,
            thread_id,
            title,
        }
    } else {
        GetCommentsResponse::Error { thread_id }
    }
}

fn parse_comments(data: &[Value]) -> Vec<Comment> {
    let mut comments = data
        .iter()
        .filter_map(|x| {
            if x["kind"] != "t1" {
                return None;
            }
            let data = &x["data"];
            if data["stickied"] == true {
                return None;
            }
            let author = data["author"].as_str().map(String::from);
            let body_html = data["body_html"]
                .as_str()
                .map(html_escape::decode_html_entities)
                .map(String::from);
            let created_utc = data["created_utc"].as_f64();
            let id = data["id"].as_str().map(String::from);
            let replies = data["replies"]["data"]["children"].as_array();
            let replies = if let Some(replies) = replies {
                parse_comments(replies)
            } else {
                Vec::new()
            };
            let score = data["score"].as_i64();
            if let Some(author) = author
                && let Some(body_html) = body_html
                && let Some(created_utc) = created_utc
                && let Some(id) = id
                && let Some(score) = score
            {
                Some(Comment {
                    author,
                    body_html,
                    created_utc,
                    id,
                    replies,
                    score,
                })
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    comments.reverse();
    comments
}
