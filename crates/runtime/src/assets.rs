use std::borrow::Cow;

use crate::utils::http::{RequestData, ResponseData, http_err};
use conduit_common::{Project, RemoteUrl};
use ureq::Agent;
use wry::http::{HeaderValue, Method, Response, StatusCode, header::CONTENT_TYPE};

pub enum Assets {
    Bundled,
    Remote { agent: Agent, base: RemoteUrl },
}

pub fn create_asset_handler(
    project: Project,
    assets: Assets,
) -> impl Fn(&str, RequestData) -> ResponseData {
    move |_webview_id: &str, request: RequestData| {
        if request.method() != Method::GET {
            return http_err(StatusCode::METHOD_NOT_ALLOWED);
        }

        let path = request.uri().path().trim_start_matches('/');

        match &assets {
            Assets::Bundled => serve_bundled(project, path),
            Assets::Remote { agent, base } => serve_remote(agent, base, path, &request),
        }
    }
}

fn serve_bundled(project: Project, path: &str) -> ResponseData {
    match project.assets.get(path) {
        Some(file) => {
            let mut response = Response::new(file.data().into());

            if let Some(mime_type) = file.mimetype() {
                let header = HeaderValue::from_static(mime_type);
                response.headers_mut().insert(CONTENT_TYPE, header);
            }

            response
        }

        None if project.is_debug() => {
            let mut list = format!("Resource not found by path {path}. All bundled resources:\n");
            for (path, _) in project.assets.iter_all() {
                list.push_str(path);
                list.push('\n');
            }

            let bytes = list.as_bytes().to_vec();
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Cow::Owned(bytes))
                .unwrap()
        }

        None => http_err(StatusCode::NOT_FOUND),
    }
}

fn serve_remote(
    agent: &Agent,
    base: &RemoteUrl,
    path: &str,
    request: &RequestData,
) -> ResponseData {
    let url = match base.resolve(path) {
        Ok(url) => url,
        Err(err) => {
            tracing::warn!("Rejecting asset request for {path}: {err}");
            return http_err(StatusCode::BAD_REQUEST);
        }
    };

    let mut outgoing = agent.get(url.as_str());
    // Let the webview's own cache revalidate against the origin too.
    for name in ["if-none-match", "if-modified-since"] {
        if let Some(value) = request.headers().get(name) {
            outgoing = outgoing.header_raw(name, value.as_bytes());
        }
    }

    let mut response = match outgoing.call() {
        Ok(response) => response,
        Err(err) => {
            tracing::warn!("Failed to fetch {url}: {err}");
            return http_err(StatusCode::BAD_GATEWAY);
        }
    };

    let status = StatusCode::from_u16(response.status().as_u16()).unwrap();
    let mut builder = Response::builder().status(status);
    for name in ["content-type", "cache-control", "etag", "last-modified"] {
        if let Some(value) = response.headers().get(name)
            && let Ok(value) = HeaderValue::from_bytes(value.as_bytes())
        {
            builder = builder.header(name, value);
        }
    }

    let bytes = match response.body_mut().read_to_vec() {
        Ok(bytes) => bytes,
        Err(err) => {
            tracing::warn!("Failed to read {url}: {err}");
            return http_err(StatusCode::BAD_GATEWAY);
        }
    };

    builder.body(Cow::Owned(bytes)).unwrap()
}
