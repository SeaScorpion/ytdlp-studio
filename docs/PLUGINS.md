# Plugins

A plugin is an [MCP](https://modelcontextprotocol.io) server that the app starts and talks to over standard input and output. It is packaged with the [MCPB](https://github.com/modelcontextprotocol/mcpb) `manifest.json`, as a folder or as a zipped `.mcpb` file.

The app does not run a plugin until someone turns it on, and shows the exact command first. Plugins are not sandboxed.

## Manifest

```json
{
  "manifest_version": "0.3",
  "name": "my-tagger",
  "display_name": "My tagger",
  "version": "1.0.0",
  "description": "Suggests tags for videos",
  "author": { "name": "You" },
  "server": {
    "type": "python",
    "entry_point": "server.py",
    "mcp_config": {
      "command": "python",
      "args": ["${__dirname}/server.py"],
      "env": { "MODEL": "${user_config.model}", "API_KEY": "${user_config.api_key}" }
    }
  },
  "user_config": {
    "model": { "type": "string", "title": "Model", "default": "" },
    "api_key": { "type": "string", "title": "API key", "sensitive": true }
  }
}
```

- `user_config` fields appear on the Plugins screen. Types: `string`, `number`, `boolean`, `file`, `directory`.
- Fields marked `sensitive` are kept in Windows Credential Manager, not in the app's files.
- `mcp_config.platform_overrides` is supported.

## Suggesting tags

If the server has a tool named `suggest_tags`, the Library shows a **Suggest tags** button. The person reviews every suggestion before it is saved and written to the file.

The tool receives:

```json
{
  "videos": [{
    "id": "12", "title": "…", "description": "…", "channel": "…", "playlist": "…", "duration_seconds": 754,
    "site": "Youtube", "site_tags": [], "site_category": "Education", "tags": [], "category": ""
  }],
  "categories": ["Learning", "Music"],
  "known_tags": ["Tutorial"]
}
```

`categories` is the person's own list from **Tag rules**. Prefer it, and reuse `known_tags`, so near-duplicates do not build up.

Return this as `structuredContent`, or as JSON text:

```json
{ "results": [{ "id": "12", "tags": ["Tutorial"], "category": "Learning" }] }
```

Each video may have up to 20 tags of 80 characters. Calls time out after 10 minutes.

The host is `crates/core/src/plugins.rs`, and `plugin_round_trip` in `crates/core/tests/end_to_end.rs` is a complete working example. New abilities can be added the same way, by choosing a tool name and calling it.
