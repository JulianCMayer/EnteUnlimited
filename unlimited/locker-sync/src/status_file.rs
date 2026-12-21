//! Statusdatei pro Root und Konto: der zuletzt ermittelte Sync-Stand jeder Datei als CSV
//! (ZIEL.md, Abschnitt "Statusdatei"). Sie wird immer vollständig und atomar neu geschrieben
//! (temporäre Datei, dann umbenennen), damit nie eine halbe Liste liegen bleibt.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};

use crate::{
    engine::{Row, State},
    state,
};

const HEADER: [&str; 8] = ["zustand", "tag", "titel", "groesse", "geaendert", "server_id", "detail", "geprueft"];
const SEP: char = ';';

pub fn path(root: &Path, user_id: i64) -> PathBuf {
    state::state_dir().join(format!("{}-status.csv", state::root_id(root, user_id)))
}

/// Der gespeicherte Stand: Zeilen und Zeitpunkt der Prüfung (ISO 8601, UTC).
pub struct Saved {
    pub rows: Vec<Row>,
    pub checked: String,
}

fn quote(field: &str) -> String {
    if field.contains([SEP, '"', '\n', '\r']) || field.starts_with(' ') || field.ends_with(' ') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

pub fn write(root: &Path, user_id: i64, rows: &[Row], checked: &str) -> Result<PathBuf> {
    let target = path(root, user_id);
    let dir = target.parent().context("Zustandsordner fehlt")?;
    fs::create_dir_all(dir)?;
    let mut out = String::with_capacity(rows.len() * 96 + 128);
    out.push_str(&HEADER.join(";"));
    out.push('\n');
    for row in rows {
        let fields = [
            row.state.label().to_owned(),
            row.collection.clone(),
            row.title.clone(),
            row.size.map(|s| s.to_string()).unwrap_or_default(),
            row.mtime_ms.map(state::iso_from_ms).unwrap_or_default(),
            row.server_id.map(|s| s.to_string()).unwrap_or_default(),
            row.detail.clone(),
            checked.to_owned(),
        ];
        let line: Vec<String> = fields.iter().map(|f| quote(f)).collect();
        out.push_str(&line.join(";"));
        out.push('\n');
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(out.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(&target).map_err(|e| e.error)?;
    Ok(target)
}

/// Zerlegt CSV mit `;`, Anführungszeichen und Zeilenumbrüchen in Feldern.
pub fn parse(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => in_quotes = false,
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => in_quotes = true,
            SEP => record.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

/// Liest den gespeicherten Stand. `None`, wenn es noch keinen gibt.
pub fn read(root: &Path, user_id: i64) -> Result<Option<Saved>> {
    let file = path(root, user_id);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("{} nicht lesbar", file.display())),
    };
    let mut records = parse(&text).into_iter();
    match records.next() {
        Some(header) if header == HEADER => {}
        _ => bail!("{} hat ein unbekanntes Format", file.display()),
    }
    let mut checked = String::new();
    let mut rows = Vec::new();
    for record in records {
        let [zustand, tag, titel, groesse, _geaendert, server_id, detail, geprueft] = record.as_slice() else {
            continue;
        };
        let Some(state) = State::from_label(zustand) else { continue };
        if checked.is_empty() {
            checked = geprueft.clone();
        }
        rows.push(Row {
            collection: tag.clone(),
            title: titel.clone(),
            state,
            size: groesse.parse().ok(),
            mtime_ms: None,
            server_id: server_id.parse().ok(),
            detail: detail.clone(),
        });
    }
    if checked.is_empty() {
        checked = fs::metadata(&file).map(|m| state::iso_from_ms(state::mtime_ms(&m))).unwrap_or_default();
    }
    Ok(Some(Saved { rows, checked }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_roundtrip() {
        let tricky = ["a;b", "sagt \"hallo\"", "zwei\nZeilen", " Leerzeichen ", "normal"];
        let line: Vec<String> = tricky.iter().map(|f| quote(f)).collect();
        let text = format!("{}\n", line.join(";"));
        assert_eq!(parse(&text), vec![tricky.iter().map(|s| s.to_string()).collect::<Vec<_>>()]);
    }

    #[test]
    fn every_state_label_roundtrips() {
        // Auch der neue Zustand `nicht ausgewählt` muss aus der Datei wieder gelesen werden.
        for state in State::ORDER {
            assert_eq!(State::from_label(state.label()), Some(state));
        }
        assert_eq!(State::Excluded.label(), "nicht ausgewählt");
        assert_eq!(State::Excluded.rank(), State::ORDER.len() - 1, "abgewählt steht ganz unten");
    }
}
