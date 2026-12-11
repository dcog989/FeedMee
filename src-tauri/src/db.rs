pub mod articles;
pub mod feeds;
pub mod schema;
pub mod tags;

pub use articles::*;
pub use feeds::*;
pub use schema::*;
pub use tags::*;

/// Rows the user signalled to keep: saved, or carrying at least one tag.
/// `table` is the articles table or alias the condition applies to.
pub(crate) fn kept_articles(table: &str) -> String {
    format!("{table}.is_saved = 1 OR EXISTS (SELECT 1 FROM article_tags WHERE article_id = {table}.id)")
}

#[cfg(test)]
mod tests;
