# Reddit Stream

A web application that auto-refreshes comments for Reddit threads.

## Running

### Podman

```sh
podman build --tag reddit-stream .
podman run --publish 1024:1024 --rm reddit-stream
```

### From source

```sh
cargo run --release
```

The server starts on port 1024 by default.
Set the `PORT` environment variable to change it.
