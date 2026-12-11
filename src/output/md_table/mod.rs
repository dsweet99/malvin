mod cells;
mod feed;
mod fit;
mod render;
mod stream;

pub(crate) use feed::{
    ReadyLine, end_stdout_markdown_message, flush_stdout_markdown, push_stdout_markdown,
};
pub(crate) use stream::{MdPiece, format_markdown_document};

#[cfg(test)]
#[path = "md_table_tests.rs"]
mod md_table_tests;

#[cfg(test)]
#[path = "stream_fence_tests.rs"]
mod stream_fence_tests;
