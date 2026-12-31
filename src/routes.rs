// Bring in Infallible, a type that means "this can never fail"
use std::convert::Infallible;

// Bring in the Axum pieces we need
use axum::{
    // Path reads values from the URL, State gives access to shared data
    extract::{Path, State},
    // StatusCode is an HTTP number like 201 or 204
    http::StatusCode,
    // The tools for streaming events to the browser
    response::sse::{Event, KeepAlive, Sse},
    // Functions for matching GET and POST requests
    routing::{get, post},
    // Json reads and writes JSON, Router holds our addresses
    Json, Router,
};
// Bring in the Stream type and its .map() method
use futures_util::stream::{Stream, StreamExt};
// Bring in the json! macro and the general JSON value type
use serde_json::{json, Value};
// Bring in the channel for passing messages between tasks
use tokio::sync::mpsc;
// Bring in the wrapper that turns a channel into a stream
use tokio_stream::wrappers::ReceiverStream;
// Bring in the unique ID type
use uuid::Uuid;

// Bring in our own types from the other files
use crate::{
    // Our error type
    error::AppError,
    // Our Gemini client
    llm::LlmClient,
    // Our data shapes
    models::{
        // Chats and sidebar summaries
        Conversation, ConversationSummary, Message, Role, SendMessageRequest,
        // Replies and streaming updates
        SendMessageResponse, StreamUpdate,
    },
    // Our chat storage
    store::Store,
};

const MAX_MESSAGE_CHARS: usize = 8_000;

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub llm: LlmClient,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/conversations", get(list_conversations).post(create_conversations))
        .route("/api/conversations/{id}", get(get_conversation).delete(delete_conversation))
        .route("/api/conversations/{id}/messages", post(send_message))
        .route("/api/conversations/{id}/messages/stream", post(stream_message))
        .with_state(state)
}


async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn list_conversations(State(state): State<AppState>) -> Result<Json<Vec<ConversationSummary>>, AppError> {
    let summaries = state.store.list().await;
    Ok(Json(summaries))
}

async fn create_conversations(State(state): State<AppState>) -> Result<(StatusCode, Json<Conversation>), AppError> {
    let conversation = state.store.create().await?;
    Ok((StatusCode::CREATED, Json(conversation)))
}

async fn get_conversation(State(state): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<Conversation>, AppError> {
    let conversation = state.store.get(id).await?;
    Ok(Json(conversation))
}

async fn delete_conversation(State(state): State<AppState>, Path(id): Path<Uuid>) -> Result<StatusCode, AppError> {
    state.store.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn validate_content(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {return Err(AppError::BadRequest("Message content cannot be empty".to_string()));}
    if trimmed.chars().count() > MAX_MESSAGE_CHARS {return Err(AppError::BadRequest(format!("Message content cannot exceed {MAX_MESSAGE_CHARS} characters")))}
    Ok(trimmed.to_string())
}


async fn send_message(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<SendMessageRequest>
) -> Result<Json<SendMessageResponse>, AppError> {

    let content = validate_content(&req.content)?;
    let convo = state.store.add_message(id, Message::new(Role::User, content)).await?;

    let reply_text = match state.llm.complete(&convo.messages).await {
        Ok(text) => text,
        Err(err) => {
            let _ = state.store.pop_last_message(id).await;
            return Err(err);
        }
    };

    let reply = Message::new(Role::Assistant, reply_text);
    state.store.add_message(id, reply.clone()).await?;
    Ok(Json(SendMessageResponse { reply }))
}

async fn stream_message(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<SendMessageRequest>
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    let content = validate_content(&req.content)?;
    let convo = state.store.add_message(id, Message::new(Role::User, content)).await?;

    let (tx, rx) = mpsc::channel::<StreamUpdate>(32);

    tokio::spawn(async move {
        match state.llm.stream(&convo.messages, &tx).await {
            Ok(full_text) => {
                let reply = Message::new(Role::Assistant, full_text);
                if let Err(err) = state.store.add_message(id, reply.clone()).await {
                    let _ = tx.send(StreamUpdate::Error(err.to_string())).await;
                    return;
                }

                let _ = tx.send(StreamUpdate::Done).await;

            },

            Err(err) => {
                tracing::error!("Streaming failed: {err}");
                let _ = state.store.pop_last_message(id).await;
                let _ = tx.send(StreamUpdate::Error(err.to_string())).await;
            }
        }
    });

        let stream = ReceiverStream::new(rx).map(|update| {
            let event = match update {
                StreamUpdate::Delta(text) => Event::default().event("delta").data(json!({"text": text}).to_string()),
                StreamUpdate::Done => Event::default().event("done").data("{}"),
                StreamUpdate::Error(msg) => Event::default().event("error").data(json!({"error": msg}).to_string()),
            };
            Ok::<_, Infallible>(event)
        });

        Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}
