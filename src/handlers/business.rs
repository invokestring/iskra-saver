use paperplane::filters::any;
use paperplane::types::{BusinessConnection, BusinessMessagesDeleted, Message};
use paperplane::{Ctx, Data, HandlerResult, Router};

use crate::app::App;

async fn on_business_message(message: Ctx<Message>, app: Data<App>) -> HandlerResult {
    app.features.inbox.handle_new(&message).await?;
    Ok(())
}

async fn on_edited_business_message(message: Ctx<Message>, app: Data<App>) -> HandlerResult {
    app.features.inbox.handle_edited(&message).await?;
    Ok(())
}

async fn on_deleted_business_messages(
    deleted: Ctx<BusinessMessagesDeleted>,
    app: Data<App>,
) -> HandlerResult {
    app.features.inbox.handle_deleted(&deleted).await?;
    Ok(())
}

async fn on_business_connection(
    connection: Ctx<BusinessConnection>,
    app: Data<App>,
) -> HandlerResult {
    app.core.business.handle_update(&connection).await?;
    Ok(())
}

pub fn router() -> Router {
    Router::new()
        .business_message(any(), on_business_message)
        .edited_business_message(any(), on_edited_business_message)
        .deleted_business_messages(any(), on_deleted_business_messages)
        .business_connection(any(), on_business_connection)
}
