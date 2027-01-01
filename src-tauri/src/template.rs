use crate::{
    media::{format_duration, MediaMetadata},
    model::{AppError, FileEntry, Result},
};
use chrono::{DateTime, Datelike, FixedOffset, Local, Timelike};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path, sync::OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableDefinition {
    pub name: String,
    pub category: String,
    pub label_key: String,
    pub description_key: String,
    pub example: String,
    pub param_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_param: Option<String>,
}

struct VariableSpec {
    name: &'static str,
    category: &'static str,
    example: &'static str,
    param_kind: &'static str,
    default_param: Option<&'static str>,
}

const CATALOG_SPECS: &[VariableSpec] = &[
    VariableSpec {
        name: "Date",
        category: "date",
        example: "2000-01-01",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Time",
        category: "date",
        example: "00-00-00",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "DateTime",
        category: "date",
        example: "2000-01-01_00-00-00",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Year",
        category: "date",
        example: "2000",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Month",
        category: "date",
        example: "01",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Day",
        category: "date",
        example: "01",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Now",
        category: "date",
        example: "2000-01-01_00-00-00",
        param_kind: "dateFormat",
        default_param: Some("YYYY-MM-DD_HH-mm-ss"),
    },
    VariableSpec {
        name: "Name",
        category: "name",
        example: "report.tar.gz",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Stem",
        category: "name",
        example: "report.tar",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Ext",
        category: "name",
        example: "gz",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "CName",
        category: "name",
        example: "REPORT.tar.gz",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "CStem",
        category: "name",
        example: "REPORT.tar",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "CExt",
        category: "name",
        example: "gz",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Parent",
        category: "parent",
        example: "photos",
        param_kind: "depth",
        default_param: Some("1"),
    },
    VariableSpec {
        name: "Created",
        category: "fileTime",
        example: "2000-01-01",
        param_kind: "dateFormat",
        default_param: Some("YYYY-MM-DD"),
    },
    VariableSpec {
        name: "Modified",
        category: "fileTime",
        example: "2000-01-01",
        param_kind: "dateFormat",
        default_param: Some("YYYY-MM-DD"),
    },
    VariableSpec {
        name: "Taken",
        category: "media",
        example: "2024-07-15",
        param_kind: "dateFormat",
        default_param: Some("YYYY-MM-DD"),
    },
    VariableSpec {
        name: "TakenOrModified",
        category: "media",
        example: "2024-07-15",
        param_kind: "dateFormat",
        default_param: Some("YYYY-MM-DD"),
    },
    VariableSpec {
        name: "Camera",
        category: "media",
        example: "Apple iPhone 15 Pro",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Width",
        category: "media",
        example: "4032",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Height",
        category: "media",
        example: "3024",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Duration",
        category: "media",
        example: "03-45",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Title",
        category: "audio",
        example: "Yesterday",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Artist",
        category: "audio",
        example: "The Beatles",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Album",
        category: "audio",
        example: "Help!",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "AlbumArtist",
        category: "audio",
        example: "The Beatles",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Genre",
        category: "audio",
        example: "Rock",
        param_kind: "none",
        default_param: None,
    },
    VariableSpec {
        name: "Track",
        category: "audio",
        example: "03",
        param_kind: "width",
        default_param: Some("2"),
    },
    VariableSpec {
        name: "Disc",
        category: "audio",
        example: "1",
        param_kind: "width",
        default_param: Some("1"),
    },
    VariableSpec {
        name: "ReleaseYear",
        category: "audio",
        example: "1965",
        param_kind: "none",
        default_param: None,
    },
];

pub fn variables() -> &'static [VariableDefinition] {
    static CATALOG: OnceLock<Vec<VariableDefinition>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        CATALOG_SPECS
            .iter()
            .map(|spec| VariableDefinition {
                name: spec.name.to_string(),
                category: spec.category.to_string(),
                label_key: format!("variables.{}.label", spec.name),
                description_key: format!("variables.{}.description", spec.name),
                example: spec.example.to_string(),
                param_kind: spec.param_kind.to_string(),
                default_param: spec.default_param.map(str::to_string),
            })
            .collect()
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DataSources {
    pub created_time: bool,
    pub modified_time: bool,
    pub media: bool,
    pub audio: bool,
}

impl DataSources {
    pub fn merge(&mut self, other: Self) {
        self.created_time |= other.created_time;
        self.modified_time |= other.modified_time;
        self.media |= other.media;
        self.audio |= other.audio;
    }

    pub fn any_media(&self) -> bool {
        self.media || self.audio
    }
}

#[derive(Debug, Clone)]
enum Part {
    Text(String),
    Variable {
        canonical: String,
        display_name: String,
        param: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct Template(Vec<Part>);

#[derive(Debug, Clone, Default)]
pub struct FileTimes {
    pub created: Option<DateTime<FixedOffset>>,
    pub modified: Option<DateTime<FixedOffset>>,
}

#[derive(Debug, Clone)]
pub struct TemplateSnapshot {
    pub now: DateTime<FixedOffset>,
    pub files: HashMap<String, FileTimes>,
    pub media: HashMap<String, MediaMetadata>,
}

impl Default for TemplateSnapshot {
    fn default() -> Self {
        Self {
            now: Local::now().fixed_offset(),
            files: HashMap::new(),
            media: HashMap::new(),
        }
    }
}

pub struct Context<'a> {
    pub entry: &'a FileEntry,
    pub current_name: &'a str,
    pub snapshot: &'a TemplateSnapshot,
}

// Text fragments retain regex capture syntax; resolved variable values are always literal.
pub struct ExpandedTemplate {
    parts: Vec<(String, bool)>,
    pub notice: Option<String>,
}

impl ExpandedTemplate {
    pub fn render(&self, captures: Option<&regex::Captures<'_>>) -> String {
        let mut output = String::new();
        for (text, literal) in &self.parts {
            if let Some(captures) = captures.filter(|_| !literal) {
                captures.expand(text, &mut output);
            } else {
                output.push_str(text);
            }
        }
        output
    }
}

struct Alias {
    alias: &'static str,
    canonical: &'static str,
    param: &'static str,
}

const LEGACY_ALIASES: &[Alias] = &[
    Alias {
        alias: "ParentDir",
        canonical: "Parent",
        param: "1",
    },
    Alias {
        alias: "ParentDir2",
        canonical: "Parent",
        param: "2",
    },
    Alias {
        alias: "ParentDir3",
        canonical: "Parent",
        param: "3",
    },
    Alias {
        alias: "ParentDir4",
        canonical: "Parent",
        param: "4",
    },
    Alias {
        alias: "ParentDir5",
        canonical: "Parent",
        param: "5",
    },
    Alias {
        alias: "CreatedDate",
        canonical: "Created",
        param: "YYYY-MM-DD",
    },
    Alias {
        alias: "CreatedTime",
        canonical: "Created",
        param: "HH-mm-ss",
    },
    Alias {
        alias: "CreatedDateTime",
        canonical: "Created",
        param: "YYYY-MM-DD_HH-mm-ss",
    },
    Alias {
        alias: "ModifiedDate",
        canonical: "Modified",
        param: "YYYY-MM-DD",
    },
    Alias {
        alias: "ModifiedTime",
        canonical: "Modified",
        param: "HH-mm-ss",
    },
    Alias {
        alias: "ModifiedDateTime",
        canonical: "Modified",
        param: "YYYY-MM-DD_HH-mm-ss",
    },
];

fn syntax_error(
    reason: &str,
    variable: &str,
    param: Option<&str>,
    start: usize,
    end: usize,
) -> AppError {
    let mut error = AppError::new("invalidRule", reason);
    let mut map = HashMap::new();
    map.insert("variable".into(), variable.into());
    if let Some(param) = param {
        map.insert("param".into(), param.into());
    }
    map.insert("start".into(), start.to_string());
    map.insert("end".into(), end.to_string());
    error.params = Some(map);
    error
}

const DATE_TOKENS: &[&str] = &[
    "YYYY", "YY", "MM", "M", "DD", "D", "HH", "H", "mm", "m", "ss", "s",
];

fn has_date_token(fmt: &str) -> bool {
    let bytes = fmt.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(token) = DATE_TOKENS.iter().find(|t| fmt[i..].starts_with(**t)) {
            let _ = token;
            return true;
        }
        let ch = fmt[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
    false
}

pub fn format_date_tokens(dt: &DateTime<FixedOffset>, fmt: &str) -> String {
    let mut out = String::with_capacity(fmt.len() + 8);
    let mut i = 0;
    while i < fmt.len() {
        if let Some(&token) = DATE_TOKENS.iter().find(|t| fmt[i..].starts_with(**t)) {
            match token {
                "YYYY" => out.push_str(&format!("{:04}", dt.year())),
                "YY" => out.push_str(&format!("{:02}", dt.year().rem_euclid(100))),
                "MM" => out.push_str(&format!("{:02}", dt.month())),
                "M" => out.push_str(&dt.month().to_string()),
                "DD" => out.push_str(&format!("{:02}", dt.day())),
                "D" => out.push_str(&dt.day().to_string()),
                "HH" => out.push_str(&format!("{:02}", dt.hour())),
                "H" => out.push_str(&dt.hour().to_string()),
                "mm" => out.push_str(&format!("{:02}", dt.minute())),
                "m" => out.push_str(&dt.minute().to_string()),
                "ss" => out.push_str(&format!("{:02}", dt.second())),
                "s" => out.push_str(&dt.second().to_string()),
                _ => unreachable!(),
            }
            i += token.len();
        } else {
            let ch = fmt[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    sanitize_filename_fragment(&out)
}

pub fn sanitize_filename_fragment(value: &str) -> String {
    let replaced: String = value
        .chars()
        .map(|ch| {
            if ch < ' ' || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                ch
            }
        })
        .collect();
    replaced.trim().trim_end_matches('.').trim_end().to_string()
}

fn validate_param(
    spec: &VariableDefinition,
    display_name: &str,
    param: &str,
    start: usize,
    end: usize,
) -> Result<()> {
    if param.is_empty()
        || param.chars().count() > 64
        || param
            .chars()
            .any(|c| matches!(c, '<' | '>' | '\0' | '\r' | '\n'))
    {
        return Err(syntax_error(
            "invalidVariableParam",
            display_name,
            Some(param),
            start,
            end,
        ));
    }
    let valid = match spec.param_kind.as_str() {
        "none" => false,
        "dateFormat" => has_date_token(param),
        "depth" => param.parse::<usize>().is_ok_and(|n| (1..=64).contains(&n)),
        "width" => param.parse::<usize>().is_ok_and(|n| (1..=16).contains(&n)),
        _ => false,
    };
    if !valid {
        return Err(syntax_error(
            "invalidVariableParam",
            display_name,
            Some(param),
            start,
            end,
        ));
    }
    Ok(())
}

impl Template {
    pub fn parse(input: &str) -> Result<Self> {
        let mut chars = input.char_indices().peekable();
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut utf16_pos = 0usize;
        let advance = |chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
                       utf16_pos: &mut usize|
         -> Option<(usize, char)> {
            let item = chars.next()?;
            *utf16_pos += item.1.len_utf16();
            Some(item)
        };

        while let Some((_, ch)) = advance(&mut chars, &mut utf16_pos) {
            match ch {
                '<' | '>' if chars.peek().is_some_and(|&(_, next)| next == ch) => {
                    let _ = advance(&mut chars, &mut utf16_pos);
                    text.push(ch);
                }
                '<' => {
                    let start = utf16_pos - ch.len_utf16();
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text)));
                    }
                    let mut name = String::new();
                    let mut param: Option<String> = None;
                    let mut closed = false;
                    while let Some((_, next)) = advance(&mut chars, &mut utf16_pos) {
                        if next == '>' {
                            closed = true;
                            break;
                        }
                        if let Some(buf) = param.as_mut() {
                            if matches!(next, '<' | '\0' | '\r' | '\n') {
                                return Err(syntax_error(
                                    "templateSyntax",
                                    &name,
                                    Some(buf),
                                    start,
                                    utf16_pos,
                                ));
                            }
                            buf.push(next);
                        } else if next == ':' {
                            if name.is_empty() {
                                return Err(syntax_error(
                                    "templateSyntax",
                                    &name,
                                    None,
                                    start,
                                    utf16_pos,
                                ));
                            }
                            param = Some(String::new());
                        } else {
                            if !next.is_ascii_alphanumeric() {
                                return Err(syntax_error(
                                    "templateSyntax",
                                    &name,
                                    None,
                                    start,
                                    utf16_pos,
                                ));
                            }
                            name.push(next);
                        }
                    }
                    let end = utf16_pos;
                    if !closed || name.is_empty() {
                        return Err(syntax_error("templateSyntax", &name, None, start, end));
                    }
                    if let Some(alias) = LEGACY_ALIASES
                        .iter()
                        .find(|a| a.alias.eq_ignore_ascii_case(&name))
                    {
                        if let Some(extra) = &param {
                            return Err(syntax_error(
                                "invalidVariableParam",
                                alias.alias,
                                Some(extra),
                                start,
                                end,
                            ));
                        }
                        parts.push(Part::Variable {
                            canonical: alias.canonical.to_string(),
                            display_name: alias.alias.to_string(),
                            param: Some(alias.param.to_string()),
                        });
                        continue;
                    }
                    let variable = variables()
                        .iter()
                        .find(|v| v.name.eq_ignore_ascii_case(&name))
                        .ok_or_else(|| syntax_error("unknownVariable", &name, None, start, end))?;
                    if let Some(p) = &param {
                        validate_param(variable, &variable.name, p, start, end)?;
                    }
                    parts.push(Part::Variable {
                        canonical: variable.name.clone(),
                        display_name: variable.name.clone(),
                        param: param.or_else(|| variable.default_param.clone()),
                    });
                }
                '>' => {
                    let start = utf16_pos - ch.len_utf16();
                    return Err(syntax_error("templateSyntax", "", None, start, utf16_pos));
                }
                _ => text.push(ch),
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(Self(parts))
    }

    pub fn required_sources(&self) -> DataSources {
        let mut sources = DataSources::default();
        for part in &self.0 {
            if let Part::Variable { canonical, .. } = part {
                match canonical.as_str() {
                    "Created" => sources.created_time = true,
                    "Modified" => sources.modified_time = true,
                    "Taken" | "Camera" | "Width" | "Height" => sources.media = true,
                    "TakenOrModified" => {
                        sources.media = true;
                        sources.modified_time = true;
                    }
                    "Duration" => {
                        sources.media = true;
                        sources.audio = true;
                    }
                    "Title" | "Artist" | "Album" | "AlbumArtist" | "Genre" | "Track" | "Disc"
                    | "ReleaseYear" => sources.audio = true,
                    _ => {}
                }
            }
        }
        sources
    }

    pub fn needs_created(&self) -> bool {
        self.required_sources().created_time
    }

    pub fn needs_modified(&self) -> bool {
        self.required_sources().modified_time
    }

    pub fn expand(&self, context: &Context<'_>) -> Result<ExpandedTemplate> {
        let mut notice = None;
        let mut parts = Vec::with_capacity(self.0.len());
        for part in &self.0 {
            match part {
                Part::Text(text) => parts.push((text.clone(), false)),
                Part::Variable {
                    canonical,
                    display_name,
                    param,
                } => {
                    let (value, part_notice) =
                        context.resolve(canonical, display_name, param.as_deref())?;
                    if notice.is_none() {
                        notice = part_notice;
                    }
                    parts.push((value, true));
                }
            }
        }
        Ok(ExpandedTemplate { parts, notice })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateToken {
    pub start: usize,
    pub end: usize,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateValidation {
    pub valid: bool,
    pub tokens: Vec<TemplateToken>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<AppError>,
}

pub fn validate_template(input: &str) -> TemplateValidation {
    let mut chars = input.char_indices().peekable();
    let mut tokens = Vec::new();
    let mut first_error: Option<AppError> = None;
    let mut utf16_pos = 0usize;
    let advance = |chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
                   utf16_pos: &mut usize|
     -> Option<(usize, char)> {
        let item = chars.next()?;
        *utf16_pos += item.1.len_utf16();
        Some(item)
    };
    fn record_error(
        tokens: &mut Vec<TemplateToken>,
        first_error: &mut Option<AppError>,
        err: AppError,
        start: usize,
        end: usize,
    ) {
        if first_error.is_none() {
            *first_error = Some(err);
        }
        tokens.push(TemplateToken {
            start,
            end,
            kind: "error".into(),
        });
    }

    while let Some((_, ch)) = advance(&mut chars, &mut utf16_pos) {
        match ch {
            '<' | '>' if chars.peek().is_some_and(|&(_, next)| next == ch) => {
                let start = utf16_pos - ch.len_utf16();
                let _ = advance(&mut chars, &mut utf16_pos);
                tokens.push(TemplateToken {
                    start,
                    end: utf16_pos,
                    kind: "escape".into(),
                });
            }
            '<' => {
                let start = utf16_pos - ch.len_utf16();
                let mut name = String::new();
                let mut param: Option<String> = None;
                let mut closed = false;
                let mut bad_syntax = false;
                while let Some((_, next)) = advance(&mut chars, &mut utf16_pos) {
                    if next == '>' {
                        closed = true;
                        break;
                    }
                    if let Some(buf) = param.as_mut() {
                        if matches!(next, '<' | '\0' | '\r' | '\n') {
                            bad_syntax = true;
                            break;
                        }
                        buf.push(next);
                    } else if next == ':' {
                        if name.is_empty() {
                            bad_syntax = true;
                            break;
                        }
                        param = Some(String::new());
                    } else {
                        if !next.is_ascii_alphanumeric() {
                            bad_syntax = true;
                            break;
                        }
                        name.push(next);
                    }
                }
                let end = utf16_pos;
                if bad_syntax {
                    // Consume through a matching '>' if present so subsequent tokens still highlight.
                    if let Some((_, _)) = chars.peek() {
                        while let Some((_, next)) = chars.peek().copied() {
                            if next == '<' {
                                break;
                            }
                            let _ = advance(&mut chars, &mut utf16_pos);
                            if next == '>' {
                                break;
                            }
                        }
                    }
                    record_error(
                        &mut tokens,
                        &mut first_error,
                        syntax_error("templateSyntax", &name, param.as_deref(), start, utf16_pos),
                        start,
                        utf16_pos,
                    );
                    continue;
                }
                if !closed || name.is_empty() {
                    record_error(
                        &mut tokens,
                        &mut first_error,
                        syntax_error("templateSyntax", &name, None, start, end),
                        start,
                        end,
                    );
                    continue;
                }
                if let Some(alias) = LEGACY_ALIASES
                    .iter()
                    .find(|a| a.alias.eq_ignore_ascii_case(&name))
                {
                    if let Some(extra) = &param {
                        record_error(
                            &mut tokens,
                            &mut first_error,
                            syntax_error(
                                "invalidVariableParam",
                                alias.alias,
                                Some(extra),
                                start,
                                end,
                            ),
                            start,
                            end,
                        );
                    } else {
                        tokens.push(TemplateToken {
                            start,
                            end,
                            kind: "variable".into(),
                        });
                    }
                    continue;
                }
                let Some(variable) = variables()
                    .iter()
                    .find(|v| v.name.eq_ignore_ascii_case(&name))
                else {
                    record_error(
                        &mut tokens,
                        &mut first_error,
                        syntax_error("unknownVariable", &name, None, start, end),
                        start,
                        end,
                    );
                    continue;
                };
                if let Some(p) = &param {
                    if let Err(err) = validate_param(variable, &variable.name, p, start, end) {
                        record_error(&mut tokens, &mut first_error, err, start, end);
                        continue;
                    }
                }
                tokens.push(TemplateToken {
                    start,
                    end,
                    kind: "variable".into(),
                });
            }
            '>' => {
                let start = utf16_pos - ch.len_utf16();
                record_error(
                    &mut tokens,
                    &mut first_error,
                    syntax_error("templateSyntax", "", None, start, utf16_pos),
                    start,
                    utf16_pos,
                );
            }
            _ => {}
        }
    }

    TemplateValidation {
        valid: first_error.is_none(),
        tokens,
        error: first_error,
    }
}

fn split_name(name: &str, directory: bool) -> (&str, &str) {
    match name.rfind('.').filter(|&i| !directory && i > 0) {
        Some(i) => (&name[..i], &name[i + 1..]),
        None => (name, ""),
    }
}

fn clean_or_unavailable(raw: Option<&str>, display_name: &str, reason: &str) -> Result<String> {
    raw.map(sanitize_filename_fragment)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::new("variableUnavailable", "")
                .with_params([("variable", display_name), ("reason", reason)])
        })
}

impl Context<'_> {
    fn unavailable(&self, display_name: &str, reason: &str) -> AppError {
        AppError::new("variableUnavailable", "")
            .with_params([("variable", display_name), ("reason", reason)])
    }

    fn resolve(
        &self,
        canonical: &str,
        display_name: &str,
        param: Option<&str>,
    ) -> Result<(String, Option<String>)> {
        let directory = self.entry.kind == "directory";
        let original = split_name(&self.entry.name, directory);
        let current = split_name(self.current_name, directory);
        let media = self.snapshot.media.get(&self.entry.id);
        let value = match canonical {
            "Name" => self.entry.name.clone(),
            "Stem" => original.0.into(),
            "Ext" => original.1.into(),
            "CName" => self.current_name.into(),
            "CStem" => current.0.into(),
            "CExt" => current.1.into(),
            "Date" => format_date_tokens(&self.snapshot.now, "YYYY-MM-DD"),
            "Time" => format_date_tokens(&self.snapshot.now, "HH-mm-ss"),
            "DateTime" => format_date_tokens(&self.snapshot.now, "YYYY-MM-DD_HH-mm-ss"),
            "Year" => format_date_tokens(&self.snapshot.now, "YYYY"),
            "Month" => format_date_tokens(&self.snapshot.now, "MM"),
            "Day" => format_date_tokens(&self.snapshot.now, "DD"),
            "Now" => format_date_tokens(&self.snapshot.now, param.unwrap_or("YYYY-MM-DD_HH-mm-ss")),
            "Parent" => {
                let depth = param.and_then(|p| p.parse::<usize>().ok()).unwrap_or(1);
                Path::new(&self.entry.path)
                    .ancestors()
                    .nth(depth)
                    .and_then(Path::file_name)
                    .and_then(|name| name.to_str())
                    .ok_or_else(|| self.unavailable(display_name, "parentMissing"))?
                    .into()
            }
            "Created" | "Modified" => {
                let created = canonical == "Created";
                let time = self
                    .snapshot
                    .files
                    .get(&self.entry.id)
                    .and_then(|times| {
                        if created {
                            times.created.as_ref()
                        } else {
                            times.modified.as_ref()
                        }
                    })
                    .ok_or_else(|| {
                        self.unavailable(
                            display_name,
                            if created {
                                "createdTimeUnavailable"
                            } else {
                                "modifiedTimeUnavailable"
                            },
                        )
                    })?;
                format_date_tokens(time, param.unwrap_or("YYYY-MM-DD"))
            }
            "Taken" => {
                let time = media
                    .and_then(|m| m.taken.as_ref())
                    .ok_or_else(|| self.unavailable(display_name, "takenTimeUnavailable"))?;
                format_date_tokens(time, param.unwrap_or("YYYY-MM-DD"))
            }
            "TakenOrModified" => {
                let fmt = param.unwrap_or("YYYY-MM-DD");
                if let Some(time) = media.and_then(|m| m.taken.as_ref()) {
                    return Ok((format_date_tokens(time, fmt), None));
                }
                let modified = self
                    .snapshot
                    .files
                    .get(&self.entry.id)
                    .and_then(|times| times.modified.as_ref())
                    .ok_or_else(|| self.unavailable(display_name, "takenTimeUnavailable"))?;
                return Ok((
                    format_date_tokens(modified, fmt),
                    Some("takenFallbackModified".into()),
                ));
            }
            "Camera" => clean_or_unavailable(
                media.and_then(|m| m.camera.as_deref()),
                display_name,
                "mediaMetadataUnavailable",
            )?,
            "Width" => media
                .and_then(|m| m.width)
                .map(|v| v.to_string())
                .ok_or_else(|| self.unavailable(display_name, "mediaMetadataUnavailable"))?,
            "Height" => media
                .and_then(|m| m.height)
                .map(|v| v.to_string())
                .ok_or_else(|| self.unavailable(display_name, "mediaMetadataUnavailable"))?,
            "Duration" => media
                .and_then(|m| m.duration_secs)
                .map(format_duration)
                .ok_or_else(|| self.unavailable(display_name, "mediaMetadataUnavailable"))?,
            "Title" => clean_or_unavailable(
                media.and_then(|m| m.title.as_deref()),
                display_name,
                "audioTagUnavailable",
            )?,
            "Artist" => clean_or_unavailable(
                media.and_then(|m| m.artist.as_deref()),
                display_name,
                "audioTagUnavailable",
            )?,
            "Album" => clean_or_unavailable(
                media.and_then(|m| m.album.as_deref()),
                display_name,
                "audioTagUnavailable",
            )?,
            "AlbumArtist" => clean_or_unavailable(
                media.and_then(|m| m.album_artist.as_deref()),
                display_name,
                "audioTagUnavailable",
            )?,
            "Genre" => clean_or_unavailable(
                media.and_then(|m| m.genre.as_deref()),
                display_name,
                "audioTagUnavailable",
            )?,
            "Track" => {
                let number = media
                    .and_then(|m| m.track)
                    .ok_or_else(|| self.unavailable(display_name, "audioTagUnavailable"))?;
                let width = param.and_then(|p| p.parse::<usize>().ok()).unwrap_or(2);
                format!("{number:0width$}")
            }
            "Disc" => {
                let number = media
                    .and_then(|m| m.disc)
                    .ok_or_else(|| self.unavailable(display_name, "audioTagUnavailable"))?;
                let width = param.and_then(|p| p.parse::<usize>().ok()).unwrap_or(1);
                format!("{number:0width$}")
            }
            "ReleaseYear" => media
                .and_then(|m| m.release_year)
                .map(|v| v.to_string())
                .ok_or_else(|| self.unavailable(display_name, "audioTagUnavailable"))?,
            _ => return Err(syntax_error("unknownVariable", display_name, None, 0, 0)),
        };
        Ok((value, None))
    }
}
