use std::borrow::Cow;

use crate::utils::http::{RequestData, ResponseData, http_err};
use conduit_common::Project;
use wry::http::{HeaderValue, Method, Response, StatusCode, header::CONTENT_TYPE};

pub fn create_asset_handler(project: Project) -> impl Fn(&str, RequestData) -> ResponseData {
    move |_webview_id: &str, request: RequestData| {
        if request.method() != Method::GET {
            return http_err(StatusCode::METHOD_NOT_ALLOWED);
        }

        let path = request.uri().path().trim_start_matches('/');

        match project.assets.get(&path) {
            Some(file) => {
                let mut response = Response::new(file.data().into());

                if let Some(mime_type) = file.mimetype() {
                    let header = HeaderValue::from_static(mime_type);
                    response.headers_mut().insert(CONTENT_TYPE, header);
                }

                response
            }

            None if project.is_debug() => {
                let mut list =
                    format!("Resource not found by path {path}. All bundled resources:\n");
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
}
