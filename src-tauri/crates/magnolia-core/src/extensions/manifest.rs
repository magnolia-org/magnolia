use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::search::PassKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionType {
    Tracker,
    Subtitles,
    Debrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    #[default]
    Text,
    Number,
    Checkbox,
    Select,
}

/// a setting the user fills in, handed to the script as `ctx.fields.<key>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    pub key: String,
    pub label: Option<String>,
    #[serde(rename = "type", default)]
    pub field_type: FieldType,
    /// holds a secret, such as an api key
    #[serde(default)]
    pub hidden: bool,
    pub placeholder: Option<String>,
    /// the choices of a select
    pub options: Option<Vec<String>>,
    pub default: Option<serde_json::Value>,
}

/// what a script's `manifest()` says about it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub name: String,
    pub version: Option<String>,
    pub author: Option<String>,
    /// a 64x64 png in base64
    pub icon: Option<String>,
    #[serde(rename = "type")]
    pub ext_type: ExtensionType,
    pub tracker_name: Option<String>,
    pub is_anime: Option<bool>,
    pub subtitle_source_name: Option<String>,
    /// asked by itself when playback starts, instead of only when the user wants more subtitles
    pub can_auto_fetch: Option<bool>,
    pub debrid_name: Option<String>,
    /// the search passes a tracker answers, none for all of them
    pub search_kinds: Option<Vec<PassKind>>,
    #[serde(default)]
    pub fields: Vec<FieldDef>,
}

impl ExtensionManifest {
    pub fn supports_kind(&self, kind: PassKind) -> bool {
        self.search_kinds.as_ref().is_none_or(|kinds| kinds.contains(&kind))
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        require("name", has_text(Some(&self.name)))?;
        match self.ext_type {
            ExtensionType::Tracker => {
                require("tracker_name", has_text(self.tracker_name.as_ref()))?;
                require("is_anime", self.is_anime.is_some())?;
            }
            ExtensionType::Subtitles => {
                require("subtitle_source_name", has_text(self.subtitle_source_name.as_ref()))?;
                require("can_auto_fetch", self.can_auto_fetch.is_some())?;
            }
            ExtensionType::Debrid => require("debrid_name", has_text(self.debrid_name.as_ref()))?,
        }

        let mut keys = HashSet::new();
        for field in &self.fields {
            require("key", has_text(Some(&field.key)))?;
            if !keys.insert(&field.key) {
                return Err(format!("manifest: the field '{}' appears twice", field.key));
            }
            let has_options = field.options.as_ref().is_some_and(|options| !options.is_empty());
            if field.field_type == FieldType::Select && !has_options {
                return Err(format!("manifest: the select field '{}' needs 'options'", field.key));
            }
        }
        Ok(())
    }
}

fn has_text(value: Option<&String>) -> bool {
    value.is_some_and(|text| !text.trim().is_empty())
}

fn require(key: &str, is_set: bool) -> Result<(), String> {
    if is_set {
        Ok(())
    } else {
        Err(format!("manifest: '{key}' is required"))
    }
}
