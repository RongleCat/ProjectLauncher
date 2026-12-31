use crate::models::project::Project;
use nucleo_matcher::{
    Matcher, Utf32Str,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};
use std::cmp::Reverse;

/// The results are indices into the sorted cache. Stable sorting preserves
/// pins and the user's sort order among results with equal relevance.
pub fn matches(projects: &[Project], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return (0..projects.len()).collect();
    }
    let pattern = Pattern::new(
        &query,
        CaseMatching::Ignore,
        Normalization::Smart,
        AtomKind::Fuzzy,
    );
    let mut matcher = Matcher::default();
    let mut buf = Vec::new();
    let mut score = |s: &str| pattern.score(Utf32Str::new(s, &mut buf), &mut matcher);
    let mut ranked: Vec<_> = projects
        .iter()
        .enumerate()
        .filter_map(|(index, project)| {
            let alias = project.alias.as_deref().unwrap_or_default();
            let name_score = score(&project.name).max(score(alias)).map(|n| n * 2);
            let relevance = name_score.max(score(&project.path))?;
            let prefix = project.name.to_lowercase().starts_with(&query)
                || alias.to_lowercase().starts_with(&query);
            Some((Reverse((prefix, relevance)), index))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, index)| index).collect()
}
