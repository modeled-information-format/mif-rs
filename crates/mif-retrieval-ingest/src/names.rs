//! What a document names: entities, the names they go by, and citations
//! (design, "Entities").

use std::collections::{BTreeMap, HashMap};

use mif_ontology::OntologyDefinition;
use mif_resolve::Identifier;
use mif_retrieval_core::{Alias, AliasKind, Citation, DocMeta, Entity, Mention, Names, TypeText};
use serde_json::Value;

/// How the identifier of an entity that is no document begins.
const ENTITY_URN: &str = "urn:mif:";

/// What the document with `meta` and `projection` names.
#[must_use]
pub fn names(meta: &DocMeta, projection: &Value) -> Names {
    let block = projection.get("entity");
    let own = block.and_then(|block| defined(meta, projection, block));
    let target = own
        .as_ref()
        .map_or_else(|| meta.id.to_string(), |entity| entity.urn.clone());

    let mut aliases = Vec::new();
    if let Some(entity) = &own {
        aliases.push((entity.name.clone(), target.clone(), AliasKind::Name));
    }
    let mut add = |texts: Vec<String>, kind| {
        aliases.extend(texts.into_iter().map(|text| (text, target.clone(), kind)));
    };
    add(meta.title.iter().cloned().collect(), AliasKind::Title);
    add(texts(Some(projection), "aliases"), AliasKind::Alias);
    add(texts(block, "aliases"), AliasKind::Alias);
    add(texts(block, "exemplars"), AliasKind::Exemplar);

    let mut entities: BTreeMap<String, Entity> = BTreeMap::new();
    let mut mentions: BTreeMap<String, Mention> = BTreeMap::new();
    let references = projection.get("entities").and_then(Value::as_array);
    for reference in references.into_iter().flatten() {
        let Some((entity, mention)) = named(reference) else {
            continue;
        };
        aliases.push((entity.name.clone(), entity.urn.clone(), AliasKind::Name));
        // The first says it, when a document names an entity twice.
        mentions.entry(entity.urn.clone()).or_insert(mention);
        entities.entry(entity.urn.clone()).or_insert(entity);
    }
    // What a document defines it knows better than what it only names.
    entities.extend(own.map(|entity| (entity.urn.clone(), entity)));
    Names {
        entities: entities.into_values().collect(),
        aliases: distinct(aliases),
        mentions: mentions.into_values().collect(),
        citations: citations(projection),
    }
}

/// The entity that the document with `meta` and `projection` defines, when it
/// is another than the document.
pub fn defines(meta: &DocMeta, projection: &Value) -> Option<String> {
    let entity = defined(meta, projection, projection.get("entity")?)?;
    Some(entity.urn).filter(|urn| *urn != meta.id.to_string())
}

/// `id` in the one spelling that identifiers are compared in. One that MIF has no
/// rule for is kept as it is; `None` for what is no identifier of MIF.
fn canonical(id: &str) -> Option<String> {
    let known = Identifier::parse(id).identifier.ok();
    let known = known.and_then(|id| id.urn());
    known.or_else(|| id.starts_with(ENTITY_URN).then(|| id.to_string()))
}

/// The entity that the document defines in its `entity` block.
fn defined(meta: &DocMeta, projection: &Value, block: &Value) -> Option<Entity> {
    let name = text(block, "name")?;
    let kind = text(block, "entity_type").or_else(|| meta.entity_type.clone());
    let urn = text(block, "entity_id")
        .and_then(|id| {
            let described = Identifier::of_described(&id, kind.as_deref());
            let described = described.and_then(|entity| entity.urn());
            described.or_else(|| canonical(&id))
        })
        .unwrap_or_else(|| meta.id.to_string());
    let definition = ["definition", "intent", "summary"]
        .into_iter()
        .find_map(|key| text(block, key))
        .or_else(|| meta.summary.clone());
    let mut lines = vec![name.clone()];
    lines.extend(texts(Some(projection), "aliases"));
    lines.extend(texts(Some(block), "aliases"));
    lines.extend(definition);
    Some(Entity {
        urn,
        entity_type: meta.entity_type.clone(),
        name,
        defined: true,
        text: lines.join("\n"),
    })
}

/// The entity that an item of `entities[]` names, and the part it plays.
fn named(reference: &Value) -> Option<(Entity, Mention)> {
    let node = reference.get("entity")?;
    let urn = node
        .as_str()
        .or_else(|| node.get("@id").and_then(Value::as_str))
        .or_else(|| node.get("id").and_then(Value::as_str))
        .filter(|urn| !urn.is_empty())?;
    let urn = canonical(urn).unwrap_or_else(|| urn.to_string());
    // `urn:mif:entity:<type>:<name>` says both, if nothing else does. The name can
    // have a colon.
    let known = Identifier::parse(&urn).identifier;
    let (typed, last) = if let Ok(Identifier::Entity { kind, slug }) = known {
        (Some(kind), slug)
    } else {
        let mut parts = urn.rsplit(':');
        let last = parts.next().unwrap_or_default().to_string();
        let typed = parts.next().filter(|_| urn.starts_with(ENTITY_URN));
        (typed.map(str::to_string), last)
    };
    let name = text(reference, "name").unwrap_or_else(|| last.replace('-', " "));
    let entity = Entity {
        entity_type: text(reference, "entityType").or(typed),
        defined: false,
        text: name.clone(),
        name,
        urn: urn.clone(),
    };
    let role = text(reference, "role");
    Some((entity, Mention { entity: urn, role }))
}

fn citations(projection: &Value) -> Vec<Citation> {
    let items = projection.get("citations").and_then(Value::as_array);
    let citation = |item: &Value| {
        Some(Citation {
            url: text(item, "url")?,
            title: text(item, "title"),
            role: text(item, "citationRole"),
            citation_type: text(item, "citationType"),
            relevance: item.get("relevance").and_then(Value::as_f64),
        })
    };
    items.into_iter().flatten().filter_map(citation).collect()
}

/// The entity types of `definitions` with what their vectors are made from,
/// and the names they go by.
#[must_use]
pub fn types(definitions: &HashMap<String, OntologyDefinition>) -> (Vec<TypeText>, Vec<Alias>) {
    let mut all = Vec::new();
    let mut aliases = Vec::new();
    for definition in definitions.values() {
        for kind in &definition.entity_types {
            all.push(TypeText {
                ontology_id: definition.metadata.id.clone(),
                name: kind.name.clone(),
                text: kind.embedding_doc().unwrap_or_else(|| kind.name.clone()),
            });
            let mut add = |texts: &[String], of| {
                let names = texts.iter().map(|t| t.trim()).filter(|t| !t.is_empty());
                aliases.extend(names.map(|text| (text.to_string(), kind.name.clone(), of)));
            };
            add(std::slice::from_ref(&kind.name), AliasKind::TypeName);
            add(&kind.aliases, AliasKind::TypeAlias);
            add(&kind.exemplars, AliasKind::TypeExemplar);
        }
    }
    all.sort();
    (all, distinct(aliases))
}

/// Each name of each target once, as the first of its kinds.
fn distinct(all: Vec<(String, String, AliasKind)>) -> Vec<Alias> {
    let mut kinds: BTreeMap<(String, String), AliasKind> = BTreeMap::new();
    for (alias, target, kind) in all {
        kinds
            .entry((alias, target))
            .and_modify(|known| *known = kind.min(*known))
            .or_insert(kind);
    }
    let row = |((alias, target), kind)| Alias {
        alias,
        target,
        kind,
    };
    kinds.into_iter().map(row).collect()
}

fn text(node: &Value, key: &str) -> Option<String> {
    let text = node.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The texts in the list `key` of `node`.
fn texts(node: Option<&Value>, key: &str) -> Vec<String> {
    let items = node.and_then(|node| node.get(key)?.as_array());
    let texts = items.into_iter().flatten().filter_map(Value::as_str);
    let texts = texts.map(str::trim).filter(|text| !text.is_empty());
    texts.map(str::to_string).collect()
}
