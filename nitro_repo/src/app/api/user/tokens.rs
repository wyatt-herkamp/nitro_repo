use axum::{
    Json,
    body::Body,
    extract::{Path, State},
    response::Response,
    routing::{delete, get, post},
};
use axum_extra::{TypedHeader, headers::UserAgent};
use http::StatusCode;
use nr_core::{
    database::entities::user::{
        UserType,
        auth_token::{AuthToken, NewAuthToken},
    },
    user::{permissions::RepositoryActions, scopes::NRScope, token::AuthTokenFullResponse},
};
use nr_web_core::{
    authentication::OnlySessionAllowedAuthentication, error::InternalError, utils::ResponseBuilder,
};
use serde::{Deserialize, Serialize};
use tracing::instrument;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app::NitroRepo;

pub fn token_routes() -> axum::Router<NitroRepo> {
    axum::Router::new()
        .route("/create", post(create))
        .route("/list", get(list))
        .route("/get/{id}", get(get_token))
        .route("/delete/{id}", delete(delete_token))
        .route("/revoke-all", delete(revoke_all))
}

/// Revokes every token belonging to the caller.
///
/// There was no way to do this. After a leak the only recourse was deleting tokens one at a time
/// through the UI, and only the ones you could still see.
#[utoipa::path(
    delete,
    path = "/token/revoke-all",
    responses(
        (status = 200, description = "How many tokens were revoked", body = RevokedTokensResponse),
    ),
)]
#[instrument]
async fn revoke_all(
    auth: OnlySessionAllowedAuthentication,
    State(site): State<NitroRepo>,
) -> Result<Response, InternalError> {
    // A session is required for this route, so the token being used cannot revoke itself out from
    // under the request.
    let revoked = AuthToken::delete_all_for_user(auth.get_id(), site.as_ref()).await?;
    Ok(ResponseBuilder::ok().json(&RevokedTokensResponse { revoked }))
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RevokedTokensResponse {
    pub revoked: u64,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct NewAuthTokenRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub scopes: Vec<NRScope>,
    #[serde(default)]
    pub repository_scopes: Vec<NewRepositoryScope>,
    /// How many days until the token stops working. Omit for a token that never expires.
    ///
    /// The column has always existed; nothing ever wrote it, and the profile UI showed a disabled
    /// field reading "Not implemented".
    #[serde(default)]
    pub expires_in_days: Option<i64>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct NewRepositoryScope {
    pub repository_id: Uuid,
    pub scopes: Vec<RepositoryActions>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct NewAuthTokenResponse {
    pub id: i32,
    pub token: String,
}
#[utoipa::path(
    post,
    path = "/token/create",
    //request_body = NewAuthToken,
    responses(
        (status = 200, description = "A New Auth Token was created"),
    ),
)]
async fn create(
    auth: OnlySessionAllowedAuthentication,
    TypedHeader(user_agent): TypedHeader<UserAgent>,
    State(site): State<NitroRepo>,
    Json(new_token): Json<NewAuthTokenRequest>,
) -> Result<Response, InternalError> {
    let source = format!("API Request ({})", user_agent);
    if new_token.repository_scopes.is_empty() && new_token.scopes.is_empty() {
        return Ok(Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .body("No Scopes Provided".into())
            .unwrap());
    }
    let expires_at = match new_token.expires_in_days {
        Some(days) if days <= 0 => {
            return Ok(ResponseBuilder::bad_request()
                .body("Expiry must be at least one day in the future"));
        }
        Some(days) => {
            let Ok(expires_at) = jiff::Timestamp::now()
                .checked_add(jiff::SignedDuration::from_hours(days.saturating_mul(24)))
            else {
                return Ok(ResponseBuilder::bad_request().body("Expiry is too far in the future"));
            };
            Some(expires_at)
        }
        None => None,
    };
    let repositories: Vec<(Uuid, Vec<RepositoryActions>)> = new_token
        .repository_scopes
        .into_iter()
        .map(|scope| (scope.repository_id, scope.scopes))
        .collect();
    let new_token = NewAuthToken {
        user_id: auth.get_id(),
        name: new_token.name,
        description: new_token.description,
        source,
        scopes: new_token.scopes,
        repositories,
        expires_at,
    };
    let (id, token) = new_token.insert(site.as_ref()).await?;
    let response = NewAuthTokenResponse { id, token };

    Ok(ResponseBuilder::ok().json(&response))
}
#[utoipa::path(
    get,
    path = "/token/list",
    responses(
        (status = 200, description = "A New Auth Token was created", body=[AuthTokenFullResponse]),
    ),
)]
#[instrument]
async fn list(
    auth: OnlySessionAllowedAuthentication,
    State(site): State<NitroRepo>,
) -> Result<Response, InternalError> {
    let tokens = AuthTokenFullResponse::get_all_for_user(auth.get_id(), site.as_ref()).await?;

    Ok(ResponseBuilder::ok().json(&tokens))
}
#[utoipa::path(
    get,
    path = "/token/get/{id}",
    responses(
        (status = 200, description = "A New Auth Token was created", body=AuthTokenFullResponse),
    ),
)]
#[instrument]

async fn get_token(
    auth: OnlySessionAllowedAuthentication,
    Path(id): Path<i32>,
    State(site): State<NitroRepo>,
) -> Result<Response, InternalError> {
    let tokens =
        AuthTokenFullResponse::find_by_id_and_user_id(id, auth.get_id(), site.as_ref()).await?;
    Ok(ResponseBuilder::ok().json(&tokens))
}
#[utoipa::path(
    delete,
    path = "/token/delete/{id}",
    responses(
        (status = 200, description = "Token Deleted"),
    ),
)]
#[instrument]
async fn delete_token(
    auth: OnlySessionAllowedAuthentication,
    Path(id): Path<i32>,
    State(site): State<NitroRepo>,
) -> Result<Response, InternalError> {
    let Some(token) = AuthToken::get_by_id_and_user_id(id, auth.get_id(), site.as_ref()).await?
    else {
        return Ok(Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap());
    };
    token.delete(site.as_ref()).await?;
    Ok(Response::builder()
        .status(StatusCode::NO_CONTENT)
        .body(Body::empty())
        .unwrap())
}
