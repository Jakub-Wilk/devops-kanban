//! Development links of a work item: the Git branches and pull requests linked to it, read from
//! its `ArtifactLink` relations (`vstfs:///Git/Ref/…`, `vstfs:///Git/PullRequestId/…`). Shown
//! read-only in the item dialog; commits and other artifacts are ignored.

use ado_client::RelationDto;

/// What a development link points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevTarget {
    /// The branch name, without `refs/heads/`.
    Branch(String),
    PullRequest(u32),
}

/// A branch or pull request linked to a work item. `project` and `repo` are ADO GUIDs, which the
/// web UI accepts in place of names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevLink {
    pub project: String,
    pub repo: String,
    pub target: DevTarget,
}

impl DevLink {
    /// The link's label: the branch name, or `!<id>` as ADO writes pull requests.
    pub fn label(&self) -> String {
        match &self.target {
            DevTarget::Branch(b) => b.clone(),
            DevTarget::PullRequest(id) => format!("!{id}"),
        }
    }

    /// Parses one relation; `None` for anything but a branch or pull request link.
    pub fn from_relation(rel: &RelationDto) -> Option<Self> {
        if rel.rel != "ArtifactLink" {
            return None;
        }
        let (kind, rest) = rel.url.strip_prefix("vstfs:///Git/")?.split_once('/')?;
        // `{project}%2F{repo}%2F{id}`: the separators are encoded, and so are any `/` in a
        // branch name, so decoding once yields `project/repo/id` with the branch whole.
        let decoded = percent_decode(rest)?;
        let mut parts = decoded.splitn(3, '/');
        let (project, repo, id) = (parts.next()?, parts.next()?, parts.next()?);
        let target = match kind {
            "Ref" => DevTarget::Branch(id.strip_prefix("GB")?.to_owned()),
            "PullRequestId" => DevTarget::PullRequest(id.parse().ok()?),
            _ => return None,
        };
        (!project.is_empty() && !repo.is_empty()).then(|| Self {
            project: project.to_owned(),
            repo: repo.to_owned(),
            target,
        })
    }
}

/// The branches and pull requests among `relations`, pull requests first, each in link order.
pub fn dev_links(relations: &[RelationDto]) -> Vec<DevLink> {
    let mut out: Vec<DevLink> = relations
        .iter()
        .filter_map(DevLink::from_relation)
        .collect();
    out.sort_by_key(|l| matches!(l.target, DevTarget::Branch(_)));
    out
}

/// Decodes `%XX` escapes; `None` on a malformed escape or invalid UTF-8.
fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(rel: &str, url: &str) -> RelationDto {
        RelationDto {
            rel: rel.into(),
            url: url.into(),
            attributes: None,
        }
    }

    #[test]
    fn branches_and_pull_requests() {
        let links = dev_links(&[
            rel(
                "System.LinkTypes.Hierarchy-Reverse",
                "https://dev.azure.com/o/_apis/wit/workItems/7",
            ),
            rel(
                "ArtifactLink",
                "vstfs:///Git/Ref/p-guid%2Fr-guid%2FGBfeature%2F105750-render%2Dvariants",
            ),
            rel(
                "ArtifactLink",
                "vstfs:///Git/Commit/p-guid%2Fr-guid%2Fabc123",
            ),
            rel(
                "ArtifactLink",
                "vstfs:///Git/PullRequestId/p-guid%2Fr-guid%2F4821",
            ),
            rel("ArtifactLink", "vstfs:///Git/Ref/p-guid%2Fr-guid%2FGTv1.0"),
        ]);
        assert_eq!(
            links,
            [
                DevLink {
                    project: "p-guid".into(),
                    repo: "r-guid".into(),
                    target: DevTarget::PullRequest(4821),
                },
                DevLink {
                    project: "p-guid".into(),
                    repo: "r-guid".into(),
                    target: DevTarget::Branch("feature/105750-render-variants".into()),
                },
            ]
        );
        assert_eq!(links[0].label(), "!4821");
        assert_eq!(links[1].label(), "feature/105750-render-variants");
    }

    #[test]
    fn malformed_links_are_skipped() {
        for url in [
            "vstfs:///Git/PullRequestId/p%2Fr%2Fnot-a-number",
            "vstfs:///Git/Ref/p%2Fr",
            "vstfs:///Git/Ref/p%2Fr%2FGB%ZZ",
            "vstfs:///Build/Build/12",
        ] {
            assert_eq!(
                DevLink::from_relation(&rel("ArtifactLink", url)),
                None,
                "{url}"
            );
        }
    }
}
