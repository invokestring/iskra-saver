use std::sync::Arc;

use grammers_client::message::Message;
use tokio::sync::oneshot;

pub type ReplyFilter = Arc<dyn Fn(&str) -> bool + Send + Sync>;

#[derive(Debug, Clone)]
pub struct Reply {
    pub id: i32,
    pub text: String,
}

impl Reply {
    pub fn of(message: &Message) -> Self {
        Self {
            id: message.id(),
            text: message.text().to_owned(),
        }
    }
}

pub struct Waiter {
    pub accept: ReplyFilter,
    pub bot_sender_only: bool,
    after_id: Option<i32>,
    early: Vec<Reply>,
    reply: Option<oneshot::Sender<Reply>>,
}

impl Waiter {
    pub fn new(accept: ReplyFilter, bot_sender_only: bool) -> (Self, oneshot::Receiver<Reply>) {
        let (sender, receiver) = oneshot::channel();
        let waiter = Self {
            accept,
            bot_sender_only,
            after_id: None,
            early: Vec::new(),
            reply: Some(sender),
        };
        (waiter, receiver)
    }

    pub fn is_open(&self) -> bool {
        self.reply.is_some()
    }

    pub fn offer(&mut self, reply: Reply) {
        match self.after_id {
            None if self.is_open() => self.early.push(reply),
            Some(after_id) if reply.id > after_id => {
                if let Some(sender) = self.reply.take()
                    && sender.send(reply).is_err()
                {
                    tracing::debug!("A bot reply arrived after its requester stopped waiting");
                }
            }
            _ => {}
        }
    }

    pub fn start_after(&mut self, sent_id: i32) {
        self.after_id = Some(sent_id);
        for reply in std::mem::take(&mut self.early) {
            self.offer(reply);
        }
    }
}
