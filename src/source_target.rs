#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum SourceTarget {
    #[default]
    All,

    Output(String),
}
