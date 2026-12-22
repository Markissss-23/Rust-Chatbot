use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

impl Message {
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            created_at: Utc::now(),
        }
    }
}

pub struct Conversation {
    pub id: Uuid,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub messages: Vec<Message>,
}

impl Conversation {
    pub fn new() -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title: "New chat".to_string(),
            created_at: now,
            updated_at: now,
            messages: Vec::new(),
        }
    }

    pub fn push(&mut self, message: Message) {
        if self.messages.is_empty() && message.role == Role::User {
            self.title = message.content.to_string();
        }
        self.updated_at = Utc::now();
        self.messages.push(message);
    }

}

fn make_title(text: &str) -> String {
    const MAX_CHARS: usize = 40;
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");

    if one_line.chars().count() <= MAX_CHARS {
        one_line
    } else {
        let short: String = one_line.chars().take(MAX_CHARS).collect();
        format!("{}...", short.trim_end())
    }
}

#[derive(Debug, Serialize)]
pub struct ConversationSummary {
    pub id: Uuid,
    pub title: String,
    pub updated_at: DateTime<Utc>,
    pub message_count: usize,
}

impl From<&Conversation> for ConversationSummary {
    fn from(c: &Conversation) -> Self {
        Self {
            id: c.id,
            title: c.title.clone(),
            updated_at: c.updated_at,
            message_count: c.messages.len(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SendMessageResponse {
    pub reply: String, 
}

pub enum StreamUpdate {
    Delta(String),
    Done,
    Error(String),
}