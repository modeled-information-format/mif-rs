//! The skill: how to use the tools well, for an agent to load.

use rmcp::model::{
    CacheScope, GetSkillResult, ListResourcesResult, ListSkillsResult, Resource, ResourceContents,
    Skill, SkillFrontmatter, SkillResource, SkillResources,
};

use crate::resources::FIXED_MS;

const ROOT: &str = "skill://mif-retrieval";
const NAME: &str = "mif-retrieval";
const MARKDOWN: &str = "text/markdown";

/// A file of the skill: its address, what it is, and its text.
struct File {
    address: &'static str,
    name: &'static str,
    title: &'static str,
    text: &'static str,
}

const MAIN: File = File {
    address: "skill://mif-retrieval/SKILL.md",
    name: "SKILL.md",
    title: "How to answer from these documents",
    text: include_str!("skill/SKILL.md"),
};
const TOOLS: File = File {
    address: "skill://mif-retrieval/references/tools.md",
    name: "tools.md",
    title: "One call of each tool",
    text: include_str!("skill/tools.md"),
};

impl File {
    fn resource(&self) -> Resource {
        let mut resource = Resource::new(self.address, self.name)
            .with_title(self.title)
            .with_mime_type(MARKDOWN);
        resource.size = Some(self.text.len() as u64);
        resource
    }
}

/// The files, for the list of resources.
pub fn resources() -> [Resource; 2] {
    [MAIN.resource(), TOOLS.resource()]
}

/// The file at `address`.
pub fn read(address: &str) -> Option<ResourceContents> {
    let file = [MAIN, TOOLS].into_iter().find(|f| f.address == address)?;
    Some(ResourceContents::text(file.text, address).with_mime_type(MARKDOWN))
}

/// The skill, as its file describes it.
fn skill() -> Skill {
    let mut lines = MAIN.text.lines();
    let description = lines.find_map(|line| line.strip_prefix("description: "));
    let frontmatter = SkillFrontmatter::new(NAME, description.unwrap_or_default());
    let files = [MAIN, TOOLS].map(|f| SkillResource::from_bytes(f.address, f.text.as_bytes()));
    Skill::new(
        MAIN.address,
        frontmatter,
        SkillResources::Files(files.to_vec()),
    )
}

/// The list of skills.
pub fn list() -> ListSkillsResult {
    ListSkillsResult::with_all_items(vec![skill()])
        .with_ttl_ms(FIXED_MS)
        .with_cache_scope(CacheScope::Public)
}

/// The skill at `address`.
pub fn get(address: &str) -> Option<GetSkillResult> {
    let found = GetSkillResult::new(skill())
        .with_ttl_ms(FIXED_MS)
        .with_cache_scope(CacheScope::Public);
    (address == MAIN.address).then_some(found)
}

/// What is directly in the folder at `address`.
pub fn folder(address: &str) -> Option<ListResourcesResult> {
    let files = match address.trim_end_matches('/').strip_prefix(ROOT)? {
        "" => {
            let folder = Resource::new(format!("{ROOT}/references"), "references")
                .with_mime_type("inode/directory");
            vec![MAIN.resource(), folder]
        },
        "/references" => vec![TOOLS.resource()],
        _ => return None,
    };
    let files = ListResourcesResult::with_all_items(files)
        .with_ttl_ms(FIXED_MS)
        .with_cache_scope(CacheScope::Public);
    Some(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool::Tool;

    #[test]
    fn the_skill_is_valid_and_names_every_tool() {
        let skill = skill();
        skill.validate().unwrap();
        assert!(skill.frontmatter.description.len() > 100);
        for tool in Tool::ALL {
            assert!(MAIN.text.contains(tool.name()), "{}", tool.name());
            assert!(TOOLS.text.contains(tool.name()), "{}", tool.name());
        }
    }
}
