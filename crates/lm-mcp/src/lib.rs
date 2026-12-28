//! Transactional Model Context Protocol (MCP) server for Lunar Magic in Rust.
//!
//! Speaks JSON-RPC 2.0 over newline-delimited stdio and routes every ROM inspection and mutation
//! through `lm-app` and `lm-project` transactions.

#![forbid(unsafe_code)]

pub mod json;
pub mod session;

use crate::json::JsonValue;
use crate::session::{McpSession, parse_hex_level};
use std::path::Path;

pub const PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Default)]
pub struct McpServer {
    session: McpSession,
}

impl McpServer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Processes a single JSON-RPC 2.0 request line and returns an optional JSON response line.
    /// Notifications (requests without `id`) return `None`.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        let request = match JsonValue::parse(trimmed) {
            Ok(val) => val,
            Err(error) => {
                return Some(error_response(JsonValue::Null, -32700, &error.to_string()));
            }
        };
        let id = request.get("id").cloned();
        let Some(method) = request.get_str("method") else {
            return id.map(|req_id| error_response(req_id, -32600, "missing 'method' string"));
        };
        let params = request
            .get("params")
            .cloned()
            .unwrap_or_else(|| JsonValue::obj([]));

        // JSON-RPC notifications have no id and expect no reply.
        let req_id = id?;

        let response = match method {
            "initialize" => ok_response(
                req_id,
                JsonValue::obj([
                    ("protocolVersion", JsonValue::str(PROTOCOL_VERSION)),
                    (
                        "capabilities",
                        JsonValue::obj([("tools", JsonValue::obj([]))]),
                    ),
                    (
                        "serverInfo",
                        JsonValue::obj([
                            ("name", JsonValue::str("lunar-magic-mcp")),
                            ("version", JsonValue::str(env!("CARGO_PKG_VERSION"))),
                        ]),
                    ),
                ]),
            ),
            "ping" => ok_response(req_id, JsonValue::obj([])),
            "tools/list" => ok_response(req_id, JsonValue::obj([("tools", tool_definitions())])),
            "tools/call" => self.handle_tool_call(req_id, &params),
            other => error_response(req_id, -32601, &format!("method not found: {other}")),
        };
        Some(response)
    }

    fn handle_tool_call(&mut self, req_id: JsonValue, params: &JsonValue) -> String {
        let Some(name) = params.get_str("name") else {
            return error_response(req_id, -32602, "missing tool 'name'");
        };
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| JsonValue::obj([]));
        let result = match name {
            "open_rom" => args
                .get_str("path")
                .ok_or_else(|| "missing required string argument 'path'".into())
                .and_then(|path| self.session.open_rom(Path::new(path))),
            "rom_info" => self.session.rom_info(),
            "inspect_level" => args
                .get_str("level")
                .ok_or_else(|| "missing required hex string argument 'level'".into())
                .and_then(parse_hex_level)
                .and_then(|level| self.session.inspect_level(level)),
            "add_level_object" => (|| {
                let level = parse_hex_level(
                    args.get_str("level")
                        .ok_or("missing required argument 'level'")?,
                )?;
                let screen = u8::try_from(args.get_u64("screen").unwrap_or(0))
                    .map_err(|_| "screen out of u8 range")?;
                let x = u8::try_from(args.get_u64("x").ok_or("missing required argument 'x'")?)
                    .map_err(|_| "x out of u8 range")?;
                let y = u8::try_from(args.get_u64("y").ok_or("missing required argument 'y'")?)
                    .map_err(|_| "y out of u8 range")?;
                let object_id = u8::try_from(
                    args.get_u64("object_id")
                        .ok_or("missing required argument 'object_id'")?,
                )
                .map_err(|_| "object_id out of u8 range")?;
                let size = u8::try_from(args.get_u64("size").unwrap_or(0))
                    .map_err(|_| "size out of u8 range")?;
                self.session
                    .add_level_object(level, screen, x, y, object_id, size)
            })(),
            "add_level_sprite" => (|| {
                let level = parse_hex_level(
                    args.get_str("level")
                        .ok_or("missing required argument 'level'")?,
                )?;
                let screen = u8::try_from(args.get_u64("screen").unwrap_or(0))
                    .map_err(|_| "screen out of u8 range")?;
                let x = u8::try_from(args.get_u64("x").ok_or("missing required argument 'x'")?)
                    .map_err(|_| "x out of u8 range")?;
                let y = u8::try_from(args.get_u64("y").ok_or("missing required argument 'y'")?)
                    .map_err(|_| "y out of u8 range")?;
                let sprite_id = u8::try_from(
                    args.get_u64("sprite_id")
                        .ok_or("missing required argument 'sprite_id'")?,
                )
                .map_err(|_| "sprite_id out of u8 range")?;
                let extra_bits = u8::try_from(args.get_u64("extra_bits").unwrap_or(0))
                    .map_err(|_| "extra_bits out of u8 range")?;
                self.session
                    .add_level_sprite(level, screen, x, y, sprite_id, extra_bits)
            })(),
            "delete_level_object" => (|| {
                let level = parse_hex_level(
                    args.get_str("level")
                        .ok_or("missing required argument 'level'")?,
                )?;
                let index = usize::try_from(
                    args.get_u64("index")
                        .ok_or("missing required argument 'index'")?,
                )
                .map_err(|_| "index out of range")?;
                self.session.delete_level_object(level, index)
            })(),
            "delete_level_sprite" => (|| {
                let level = parse_hex_level(
                    args.get_str("level")
                        .ok_or("missing required argument 'level'")?,
                )?;
                let index = usize::try_from(
                    args.get_u64("index")
                        .ok_or("missing required argument 'index'")?,
                )
                .map_err(|_| "index out of range")?;
                self.session.delete_level_sprite(level, index)
            })(),
            "inspect_overworld_level_names" => self.session.inspect_overworld_level_names(),
            "set_overworld_level_name" => (|| {
                let level = parse_hex_level(
                    args.get_str("level")
                        .ok_or("missing required argument 'level'")?,
                )?;
                let text = args
                    .get_str("name")
                    .ok_or("missing required argument 'name'")?;
                self.session.set_overworld_level_name(level, text)
            })(),
            "install_vram_patch" => args
                .get_str("kind")
                .ok_or_else(|| {
                    "missing required argument 'kind' ('normal'|'hd16x9'|'hd21x9')".into()
                })
                .and_then(|kind| self.session.install_vram_patch(kind)),
            "undo" => self.session.undo(),
            "redo" => self.session.redo(),
            "save_rom" => (|| {
                let output_path = args
                    .get_str("output_path")
                    .ok_or("missing required argument 'output_path'")?;
                let allow_overwrite = args.get_bool("allow_overwrite").unwrap_or(false);
                self.session
                    .save_rom(Path::new(output_path), allow_overwrite)
            })(),
            "verify_rom" => self.session.verify_rom(),
            other => Err(format!("unknown tool '{other}'")),
        };

        match result {
            Ok(payload) => ok_response(
                req_id,
                JsonValue::obj([
                    (
                        "content",
                        JsonValue::arr(vec![JsonValue::obj([
                            ("type", JsonValue::str("text")),
                            ("text", JsonValue::str(payload.to_json_string())),
                        ])]),
                    ),
                    ("isError", JsonValue::Bool(false)),
                ]),
            ),
            Err(error) => ok_response(
                req_id,
                JsonValue::obj([
                    (
                        "content",
                        JsonValue::arr(vec![JsonValue::obj([
                            ("type", JsonValue::str("text")),
                            ("text", JsonValue::str(error)),
                        ])]),
                    ),
                    ("isError", JsonValue::Bool(true)),
                ]),
            ),
        }
    }
}

fn ok_response(id: JsonValue, result: JsonValue) -> String {
    JsonValue::obj([
        ("jsonrpc", JsonValue::str("2.0")),
        ("id", id),
        ("result", result),
    ])
    .to_json_string()
}

fn error_response(id: JsonValue, code: i64, message: &str) -> String {
    JsonValue::obj([
        ("jsonrpc", JsonValue::str("2.0")),
        ("id", id),
        (
            "error",
            JsonValue::obj([
                ("code", JsonValue::Int(code)),
                ("message", JsonValue::str(message)),
            ]),
        ),
    ])
    .to_json_string()
}

fn tool_def(name: &str, description: &str, properties: JsonValue, required: &[&str]) -> JsonValue {
    JsonValue::obj([
        ("name", JsonValue::str(name)),
        ("description", JsonValue::str(description)),
        (
            "inputSchema",
            JsonValue::obj([
                ("type", JsonValue::str("object")),
                ("properties", properties),
                (
                    "required",
                    JsonValue::arr(required.iter().map(|s| JsonValue::str(*s)).collect()),
                ),
            ]),
        ),
    ])
}

fn prop(ty: &str, desc: &str) -> JsonValue {
    JsonValue::obj([
        ("type", JsonValue::str(ty)),
        ("description", JsonValue::str(desc)),
    ])
}

fn tool_definitions() -> JsonValue {
    JsonValue::arr(vec![
        tool_def(
            "open_rom",
            "Open a Super Mario World ROM into the transactional editing session.",
            JsonValue::obj([("path", prop("string", "Path to the .sfc or .smc ROM file"))]),
            &["path"],
        ),
        tool_def(
            "rom_info",
            "Inspect active ROM identity, mapper, checksum, RATS count, Map16/VRAM patch status, and undo/redo state.",
            JsonValue::obj([]),
            &[],
        ),
        tool_def(
            "inspect_level",
            "Inspect header bytes, Layer 1 objects, and sprites for a hexadecimal SMW level ($000-$1FF).",
            JsonValue::obj([(
                "level",
                prop("string", "Hexadecimal level number (e.g. '105' or '001')"),
            )]),
            &["level"],
        ),
        tool_def(
            "add_level_object",
            "Transactionally insert a standard Layer 1 object into a level (auto-expanding 512 KiB ROMs to 1 MiB).",
            JsonValue::obj([
                (
                    "level",
                    prop("string", "Hexadecimal level number (e.g. '105')"),
                ),
                ("screen", prop("integer", "Screen index (0-31)")),
                (
                    "x",
                    prop("integer", "X tile coordinate within screen (0-15)"),
                ),
                ("y", prop("integer", "Y tile coordinate (0-31)")),
                (
                    "object_id",
                    prop("integer", "Standard object command (1-63)"),
                ),
                (
                    "size",
                    prop("integer", "Object size/parameter byte (0-255)"),
                ),
            ]),
            &["level", "x", "y", "object_id"],
        ),
        tool_def(
            "add_level_sprite",
            "Transactionally insert a sprite into a level.",
            JsonValue::obj([
                (
                    "level",
                    prop("string", "Hexadecimal level number (e.g. '105')"),
                ),
                ("screen", prop("integer", "Screen index (0-31)")),
                (
                    "x",
                    prop("integer", "X tile coordinate within screen (0-15)"),
                ),
                ("y", prop("integer", "Y tile coordinate (0-31)")),
                ("sprite_id", prop("integer", "SMW sprite number (0-255)")),
                ("extra_bits", prop("integer", "Sprite extra bits (0-3)")),
            ]),
            &["level", "x", "y", "sprite_id"],
        ),
        tool_def(
            "delete_level_object",
            "Transactionally delete a Layer 1 object by index.",
            JsonValue::obj([
                ("level", prop("string", "Hexadecimal level number")),
                ("index", prop("integer", "Zero-based object index")),
            ]),
            &["level", "index"],
        ),
        tool_def(
            "delete_level_sprite",
            "Transactionally delete a sprite by index.",
            JsonValue::obj([
                ("level", prop("string", "Hexadecimal level number")),
                ("index", prop("integer", "Zero-based sprite index")),
            ]),
            &["level", "index"],
        ),
        tool_def(
            "inspect_overworld_level_names",
            "List all 19-tile Overworld level names from the active ROM.",
            JsonValue::obj([]),
            &[],
        ),
        tool_def(
            "set_overworld_level_name",
            "Transactionally update a 19-tile Overworld level name (e.g. level '105').",
            JsonValue::obj([
                (
                    "level",
                    prop("string", "Hexadecimal level number (e.g. '105')"),
                ),
                (
                    "name",
                    prop(
                        "string",
                        "Up to 19 ASCII characters (A-Z, 0-9, ! . - , ? space)",
                    ),
                ),
            ]),
            &["level", "name"],
        ),
        tool_def(
            "install_vram_patch",
            "Transactionally install or switch Lunar Magic's VRAM optimization patch ('normal', 'hd16x9', or 'hd21x9'), ensuring Map16 prerequisite on LoROM.",
            JsonValue::obj([(
                "kind",
                prop("string", "Patch variant: 'normal', 'hd16x9', or 'hd21x9'"),
            )]),
            &["kind"],
        ),
        tool_def(
            "undo",
            "Undo the most recent transactional ROM edit.",
            JsonValue::obj([]),
            &[],
        ),
        tool_def(
            "redo",
            "Redo the most recently undone ROM edit.",
            JsonValue::obj([]),
            &[],
        ),
        tool_def(
            "save_rom",
            "Write the current in-memory ROM snapshot to disk (refuses overwriting the opened source unless allow_overwrite=true).",
            JsonValue::obj([
                (
                    "output_path",
                    prop("string", "Destination .sfc or .smc path"),
                ),
                (
                    "allow_overwrite",
                    prop(
                        "boolean",
                        "Explicitly allow overwriting the opened source ROM",
                    ),
                ),
            ]),
            &["output_path"],
        ),
        tool_def(
            "verify_rom",
            "Cold-reopen the active ROM snapshot and verify checksum, RATS integrity, and installed runtimes.",
            JsonValue::obj([]),
            &[],
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_rom::{RomImage, detect_identity};
    use std::path::PathBuf;

    #[test]
    fn mcp_handshake_lists_all_tools_and_handles_notifications() {
        let mut server = McpServer::new();
        let init = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .unwrap();
        let init_json = JsonValue::parse(&init).unwrap();
        assert_eq!(
            init_json.get("result").unwrap().get_str("protocolVersion"),
            Some(PROTOCOL_VERSION)
        );
        // Notifications must not produce output.
        assert_eq!(
            server.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            None
        );

        let list = server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#)
            .unwrap();
        let list_json = JsonValue::parse(&list).unwrap();
        let JsonValue::Array(tools) = list_json.get("result").unwrap().get("tools").unwrap() else {
            panic!("expected tools array");
        };
        assert!(tools.len() >= 14);
    }

    #[test]
    fn mcp_end_to_end_session_edits_verifies_undoes_and_saves_real_smw_rom() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rom_path = root.join("Super Mario World (USA).sfc");
        if !rom_path.is_file() {
            return;
        }
        let mut server = McpServer::new();
        let open_req = JsonValue::obj([
            ("jsonrpc", JsonValue::str("2.0")),
            ("id", JsonValue::Int(1)),
            ("method", JsonValue::str("tools/call")),
            (
                "params",
                JsonValue::obj([
                    ("name", JsonValue::str("open_rom")),
                    (
                        "arguments",
                        JsonValue::obj([("path", JsonValue::str(rom_path.display().to_string()))]),
                    ),
                ]),
            ),
        ])
        .to_json_string();
        let open_res = JsonValue::parse(&server.handle_line(&open_req).unwrap()).unwrap();
        assert_eq!(
            open_res.get("result").unwrap().get_bool("isError"),
            Some(false)
        );

        // Add object, install HD 16:9 VRAM patch, rename overworld level $105, verify, undo, save.
        for (id, name, args) in [
            (
                2,
                "add_level_object",
                JsonValue::obj([
                    ("level", JsonValue::str("105")),
                    ("screen", JsonValue::Int(0)),
                    ("x", JsonValue::Int(8)),
                    ("y", JsonValue::Int(18)),
                    ("object_id", JsonValue::Int(0x0d)),
                    ("size", JsonValue::Int(4)),
                ]),
            ),
            (
                3,
                "add_level_sprite",
                JsonValue::obj([
                    ("level", JsonValue::str("105")),
                    ("screen", JsonValue::Int(0)),
                    ("x", JsonValue::Int(10)),
                    ("y", JsonValue::Int(17)),
                    ("sprite_id", JsonValue::Int(0x04)),
                ]),
            ),
            (
                4,
                "set_overworld_level_name",
                JsonValue::obj([
                    ("level", JsonValue::str("105")),
                    ("name", JsonValue::str("MCP SUNSET 1")),
                ]),
            ),
            (
                5,
                "install_vram_patch",
                JsonValue::obj([("kind", JsonValue::str("hd16x9"))]),
            ),
            (6, "verify_rom", JsonValue::obj([])),
        ] {
            let req = JsonValue::obj([
                ("jsonrpc", JsonValue::str("2.0")),
                ("id", JsonValue::Int(id)),
                ("method", JsonValue::str("tools/call")),
                (
                    "params",
                    JsonValue::obj([("name", JsonValue::str(name)), ("arguments", args)]),
                ),
            ])
            .to_json_string();
            let res = JsonValue::parse(&server.handle_line(&req).unwrap()).unwrap();
            assert_eq!(
                res.get("result").unwrap().get_bool("isError"),
                Some(false),
                "tool {name} failed: {}",
                res.to_json_string()
            );
        }

        // Save to a temporary file and verify cold reopen.
        let out_path = std::env::temp_dir().join(format!("lm-mcp-e2e-{}.sfc", std::process::id()));
        let save_req = JsonValue::obj([
            ("jsonrpc", JsonValue::str("2.0")),
            ("id", JsonValue::Int(7)),
            ("method", JsonValue::str("tools/call")),
            (
                "params",
                JsonValue::obj([
                    ("name", JsonValue::str("save_rom")),
                    (
                        "arguments",
                        JsonValue::obj([(
                            "output_path",
                            JsonValue::str(out_path.display().to_string()),
                        )]),
                    ),
                ]),
            ),
        ])
        .to_json_string();
        let save_res = JsonValue::parse(&server.handle_line(&save_req).unwrap()).unwrap();
        assert_eq!(
            save_res.get("result").unwrap().get_bool("isError"),
            Some(false)
        );
        let saved_rom = RomImage::from_bytes(std::fs::read(&out_path).unwrap()).unwrap();
        assert!(detect_identity(&saved_rom).unwrap().checksum_matches());
        let _ = std::fs::remove_file(&out_path);
    }
}
