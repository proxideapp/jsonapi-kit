//! The two query parameters that shape what a document contains: `include`
//! and `fields`.
//!
//! Both are comma-separated lists whose members must be legal member names, so
//! both reuse [`check_member_name`](crate::check_member_name).

use crate::document::Document;
use crate::error::JsonApiError;
use crate::ordered_map::OrderedMap;
use crate::resource::Resource;
use crate::validate::check_member_name;

/// Parsed `include` paths (`include=author,comments.author`). Empty means include nothing.
///
/// # Example
///
/// ```
/// use jsonapi_kit::IncludePaths;
///
/// let paths = IncludePaths::parse("author,comments.author").unwrap();
///
/// assert!(paths.contains("author"));
/// assert!(paths.contains("comments.author"));
/// assert!(!paths.contains("comments.tags"));
/// assert_eq!(paths.names().collect::<Vec<_>>(), ["author", "comments"]);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IncludePaths {
    children: OrderedMap<IncludePaths>,
}

impl IncludePaths {
    /// An empty tree — include nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a comma-separated `include` parameter.
    ///
    /// Every dot-separated segment must be a legal member name; a malformed
    /// one yields [`JsonApiError::InvalidQuery`].
    pub fn parse(include: &str) -> Result<Self, JsonApiError> {
        let mut root = Self::new();
        if include.trim().is_empty() {
            return Ok(root);
        }

        for path in include.split(',') {
            let path = path.trim();
            if path.is_empty() {
                return Err(invalid("include", "empty include path"));
            }
            root.insert_path(path)?;
        }
        Ok(root)
    }

    /// Add one dot-separated path to the tree.
    fn insert_path(&mut self, path: &str) -> Result<(), JsonApiError> {
        let mut node = self;
        for segment in path.split('.') {
            if let Err(reason) = check_member_name(segment) {
                return Err(invalid(
                    "include",
                    format!("`{segment}` in `{path}` is not a valid member name: {reason}"),
                ));
            }
            if !node.children.contains_key(segment) {
                node.children.insert(segment, Self::new());
            }
            node = node
                .children
                .get_mut(segment)
                .expect("segment was just inserted");
        }
        Ok(())
    }

    /// True when the tree contains this dot-separated path.
    pub fn contains(&self, path: &str) -> bool {
        let mut node = self;
        for segment in path.split('.') {
            match node.children.get(segment) {
                Some(child) => node = child,
                None => return false,
            }
        }
        true
    }

    /// The subtree nested under `name`.
    pub fn children(&self, name: &str) -> Option<&IncludePaths> {
        self.children.get(name)
    }

    /// The relationship names at this level, in the order they were given.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.children.keys()
    }

    /// True when nothing is to be included.
    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }

    /// How many relationship names sit at this level.
    pub fn len(&self) -> usize {
        self.children.len()
    }
}

/// Parsed `fields[type]`. Missing type = all fields; empty list = none.
///
/// # Example
///
/// ```
/// use jsonapi_kit::Fieldsets;
///
/// let fields = Fieldsets::parse([("articles", "title,author")]).unwrap();
///
/// assert!(fields.allows("articles", "title"));
/// assert!(!fields.allows("articles", "body"));
/// // An unconstrained type allows everything.
/// assert!(fields.allows("people", "anything"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fieldsets {
    by_type: OrderedMap<Vec<String>>,
}

impl Fieldsets {
    /// Constrain nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse `(type, comma-separated fields)` pairs.
    pub fn parse<'a>(
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, JsonApiError> {
        let mut fieldsets = Self::new();
        for (resource_type, fields) in pairs {
            if let Err(reason) = check_member_name(resource_type) {
                return Err(invalid(
                    format!("fields[{resource_type}]"),
                    format!("`{resource_type}` is not a valid member name: {reason}"),
                ));
            }

            let mut names = Vec::new();
            for field in fields.split(',') {
                let field = field.trim();
                if field.is_empty() {
                    // `fields[articles]=` means "no fields", not "a blank one".
                    continue;
                }
                if let Err(reason) = check_member_name(field) {
                    return Err(invalid(
                        format!("fields[{resource_type}]"),
                        format!("`{field}` is not a valid member name: {reason}"),
                    ));
                }
                names.push(field.to_owned());
            }
            fieldsets.by_type.insert(resource_type, names);
        }
        Ok(fieldsets)
    }

    /// Constrain one type directly.
    pub fn set(
        &mut self,
        resource_type: impl Into<String>,
        fields: impl IntoIterator<Item = impl Into<String>>,
    ) {
        self.by_type.insert(
            resource_type,
            fields.into_iter().map(Into::into).collect::<Vec<_>>(),
        );
    }

    /// The fields allowed for a type, or `None` when it is unconstrained.
    pub fn fields(&self, resource_type: &str) -> Option<&[String]> {
        self.by_type.get(resource_type).map(Vec::as_slice)
    }

    /// True when `field` may appear on a resource of `resource_type`.
    ///
    /// An unconstrained type allows every field.
    pub fn allows(&self, resource_type: &str, field: &str) -> bool {
        match self.by_type.get(resource_type) {
            Some(fields) => fields.iter().any(|allowed| allowed == field),
            None => true,
        }
    }

    /// True when no type is constrained.
    pub fn is_empty(&self) -> bool {
        self.by_type.is_empty()
    }

    /// How many types are constrained.
    pub fn len(&self) -> usize {
        self.by_type.len()
    }
}

impl Resource {
    /// Drop every attribute and relationship the fieldsets exclude.
    ///
    /// Identity, links, and meta are untouched — the specification's sparse
    /// fieldsets apply to fields, and `type`/`id` are not fields.
    pub fn apply_fieldsets(&mut self, fieldsets: &Fieldsets) {
        let Some(allowed) = fieldsets.fields(&self.resource_type) else {
            return;
        };
        let allowed: Vec<&str> = allowed.iter().map(String::as_str).collect();

        self.attributes
            .retain(|name, _| allowed.contains(&name.as_str()));
        self.relationships.retain(|name, _| allowed.contains(&name));
    }
}

impl Document {
    /// Apply sparse fieldsets to every resource, primary and included.
    pub fn apply_fieldsets(&mut self, fieldsets: &Fieldsets) {
        if fieldsets.is_empty() {
            return;
        }
        if let Some(data) = &mut self.data {
            for resource in data.resources_mut() {
                resource.apply_fieldsets(fieldsets);
            }
        }
        if let Some(included) = &mut self.included {
            for resource in included {
                resource.apply_fieldsets(fieldsets);
            }
        }
    }
}

/// Build an [`JsonApiError::InvalidQuery`].
fn invalid(parameter: impl Into<String>, message: impl Into<String>) -> JsonApiError {
    JsonApiError::InvalidQuery {
        parameter: parameter.into(),
        message: message.into(),
    }
}

/// One field of a `sort` parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortField {
    /// The field to sort by. A dot-separated path sorts by a field of a
    /// related resource, as in `author.name`.
    pub path: String,
    /// True when the field was written with a leading `-`.
    pub descending: bool,
}

/// Parsed `sort` fields (`sort=-created,title`), most significant first.
///
/// # Example
///
/// ```
/// use jsonapi_kit::Sort;
///
/// let sort = Sort::parse("-created,author.name").unwrap();
/// let fields = sort.fields();
///
/// assert_eq!((fields[0].path.as_str(), fields[0].descending), ("created", true));
/// assert_eq!((fields[1].path.as_str(), fields[1].descending), ("author.name", false));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sort {
    fields: Vec<SortField>,
}

impl Sort {
    /// Parse a comma-separated `sort` parameter.
    ///
    /// Every dot-separated segment must be a legal member name.
    pub fn parse(sort: &str) -> Result<Self, JsonApiError> {
        let mut fields = Vec::new();
        if sort.trim().is_empty() {
            return Ok(Self { fields });
        }
        for field in sort.split(',') {
            let field = field.trim();
            let (descending, path) = match field.strip_prefix('-') {
                Some(path) => (true, path),
                None => (false, field),
            };
            if path.is_empty() {
                return Err(invalid("sort", "empty sort field"));
            }
            for segment in path.split('.') {
                if let Err(reason) = check_member_name(segment) {
                    return Err(invalid(
                        "sort",
                        format!("`{segment}` in `{field}` is not a valid member name: {reason}"),
                    ));
                }
            }
            fields.push(SortField {
                path: path.to_owned(),
                descending,
            });
        }
        Ok(Self { fields })
    }

    /// The sort fields, most significant first.
    pub fn fields(&self) -> &[SortField] {
        &self.fields
    }

    /// True when there is nothing to sort by.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// How many sort fields there are.
    pub fn len(&self) -> usize {
        self.fields.len()
    }
}

/// The `page[…]` parameters.
///
/// The specification reserves the `page` family and leaves its members to the
/// server, so every member is kept by name.
/// The accessors read the members of the common strategies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    members: OrderedMap<String>,
}

impl Page {
    /// The value of `page[name]`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.members.get(name).map(String::as_str)
    }

    /// Set `page[name]`.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.members.insert(name, value.into());
    }

    /// The members in the order they were given.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.members
            .iter()
            .map(|(name, value)| (name, value.as_str()))
    }

    fn number_of(&self, name: &str) -> Option<u64> {
        self.get(name)?.parse().ok()
    }

    /// `page[number]`, when it is a whole number.
    pub fn number(&self) -> Option<u64> {
        self.number_of("number")
    }

    /// `page[size]`, when it is a whole number.
    pub fn size(&self) -> Option<u64> {
        self.number_of("size")
    }

    /// `page[offset]`, when it is a whole number.
    pub fn offset(&self) -> Option<u64> {
        self.number_of("offset")
    }

    /// `page[limit]`, when it is a whole number.
    pub fn limit(&self) -> Option<u64> {
        self.number_of("limit")
    }

    /// `page[cursor]`.
    pub fn cursor(&self) -> Option<&str> {
        self.get("cursor")
    }

    /// True when there are no `page` parameters.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// How many `page` parameters there are.
    pub fn len(&self) -> usize {
        self.members.len()
    }
}

/// One parameter of the `filter` family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterParam {
    /// The names in square brackets: `filter[author][name]` gives
    /// `["author", "name"]`, and a bare `filter` gives none.
    pub path: Vec<String>,
    /// The value, as it was given.
    pub value: String,
}

/// The `filter` parameters.
///
/// The specification reserves the `filter` family and leaves its meaning to
/// the server, so the parameters are kept as they were given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    params: Vec<FilterParam>,
}

impl Filter {
    /// The parameters in the order they were given.
    pub fn params(&self) -> &[FilterParam] {
        &self.params
    }

    /// The value of the first parameter with this path.
    pub fn get(&self, path: &[&str]) -> Option<&str> {
        self.params
            .iter()
            .find(|param| {
                param
                    .path
                    .iter()
                    .map(String::as_str)
                    .eq(path.iter().copied())
            })
            .map(|param| param.value.as_str())
    }

    /// True when there are no `filter` parameters.
    pub fn is_empty(&self) -> bool {
        self.params.is_empty()
    }

    /// How many `filter` parameters there are.
    pub fn len(&self) -> usize {
        self.params.len()
    }
}

/// The query string of a JSON:API request, split into its parameter families.
///
/// # Example
///
/// ```
/// use jsonapi_kit::Query;
///
/// let query = Query::parse(
///     "include=author&fields%5Barticles%5D=title,body&sort=-created&page[number]=2&filter[tag]=rust&api_key=k",
/// )
/// .unwrap();
///
/// assert!(query.include.unwrap().contains("author"));
/// assert!(query.fields.allows("articles", "title"));
/// assert!(query.sort.unwrap().fields()[0].descending);
/// assert_eq!(query.page.number(), Some(2));
/// assert_eq!(query.filter.get(&["tag"]), Some("rust"));
/// assert_eq!(query.other, [("api_key".to_owned(), "k".to_owned())]);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// `include`, when the parameter is present. Present and empty means
    /// "include nothing".
    pub include: Option<IncludePaths>,
    /// `fields[type]`.
    pub fields: Fieldsets,
    /// `sort`, when the parameter is present.
    pub sort: Option<Sort>,
    /// `page[…]`.
    pub page: Page,
    /// `filter` and `filter[…]`.
    pub filter: Filter,
    /// Every other parameter, decoded, in the order it was given.
    pub other: Vec<(String, String)>,
}

impl Query {
    /// Parse a query string, with or without the leading `?`.
    ///
    /// Names and values are percent-decoded, and `+` is read as a space.
    /// A parameter of a JSON:API family that is malformed, or that is given
    /// twice, yields [`JsonApiError::InvalidQuery`].
    pub fn parse(query: &str) -> Result<Self, JsonApiError> {
        let query = query.strip_prefix('?').unwrap_or(query);
        let mut parsed = Self::default();
        let mut fields: Vec<(String, String)> = Vec::new();

        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let name = percent_decode(name, pair)?;
            let value = percent_decode(value, &name)?;
            let (family, path) = split_family(&name)?;

            match family {
                "include" if path.is_empty() => {
                    if parsed.include.is_some() {
                        return Err(invalid("include", "the parameter is given more than once"));
                    }
                    parsed.include = Some(IncludePaths::parse(&value)?);
                }
                "sort" if path.is_empty() => {
                    if parsed.sort.is_some() {
                        return Err(invalid("sort", "the parameter is given more than once"));
                    }
                    parsed.sort = Some(Sort::parse(&value)?);
                }
                "fields" => {
                    let [resource_type] = path.as_slice() else {
                        return Err(invalid(name.as_str(), "expected `fields[type]`"));
                    };
                    if fields.iter().any(|(seen, _)| seen == resource_type) {
                        return Err(invalid(
                            name.as_str(),
                            "the parameter is given more than once",
                        ));
                    }
                    fields.push((resource_type.clone(), value));
                }
                "page" => {
                    let [member] = path.as_slice() else {
                        return Err(invalid(name.as_str(), "expected `page[name]`"));
                    };
                    if parsed.page.get(member).is_some() {
                        return Err(invalid(
                            name.as_str(),
                            "the parameter is given more than once",
                        ));
                    }
                    parsed.page.set(member.clone(), value);
                }
                "filter" => parsed.filter.params.push(FilterParam { path, value }),
                _ => parsed.other.push((name, value)),
            }
        }

        parsed.fields = Fieldsets::parse(
            fields
                .iter()
                .map(|(resource_type, value)| (resource_type.as_str(), value.as_str())),
        )?;
        Ok(parsed)
    }

    /// The names in [`other`](Self::other) that the specification reserves.
    ///
    /// A parameter name made only of the letters a to z belongs to the
    /// specification, and a server must answer `400 Bad Request` to one it
    /// does not know.
    /// A name of an implementation needs at least one other character.
    pub fn reserved_unknown(&self) -> Vec<&str> {
        self.other
            .iter()
            .map(|(name, _)| split_base(name))
            .filter(|base| !base.is_empty() && base.bytes().all(|byte| byte.is_ascii_lowercase()))
            .collect()
    }
}

/// The part of a parameter name before the first `[`.
fn split_base(name: &str) -> &str {
    name.split_once('[').map_or(name, |(base, _)| base)
}

/// Split `family[a][b]` into the family name and the names in brackets.
fn split_family(name: &str) -> Result<(&str, Vec<String>), JsonApiError> {
    let Some((family, mut rest)) = name.split_once('[') else {
        return Ok((name, Vec::new()));
    };
    // Only the families of the specification have a bracket syntax to check.
    if !matches!(family, "fields" | "page" | "filter") {
        return Ok((family, Vec::new()));
    }
    let mut path = Vec::new();
    loop {
        let Some((segment, after)) = rest.split_once(']') else {
            return Err(invalid(name, "a `[` has no matching `]`"));
        };
        if segment.contains('[') {
            return Err(invalid(name, "a `[` has no matching `]`"));
        }
        path.push(segment.to_owned());
        if after.is_empty() {
            return Ok((family, path));
        }
        let Some(next) = after.strip_prefix('[') else {
            return Err(invalid(name, "expected `[` after `]`"));
        };
        rest = next;
    }
}

/// Decode `%XX` sequences and `+`, as a query string writes them.
fn percent_decode(text: &str, parameter: &str) -> Result<String, JsonApiError> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => decoded.push(b' '),
            b'%' => {
                let hex = bytes.get(i + 1..i + 3).and_then(|pair| {
                    let high = (pair[0] as char).to_digit(16)?;
                    let low = (pair[1] as char).to_digit(16)?;
                    Some((high * 16 + low) as u8)
                });
                let Some(byte) = hex else {
                    return Err(invalid(parameter, "`%` is not followed by two hex digits"));
                };
                decoded.push(byte);
                i += 2;
            }
            byte => decoded.push(byte),
        }
        i += 1;
    }
    String::from_utf8(decoded)
        .map_err(|_| invalid(parameter, "the percent-encoding does not decode to UTF-8"))
}
