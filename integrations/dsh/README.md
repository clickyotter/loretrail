# LoreTrail for DeepSeek Harness

A native DSH bundle that connects the existing local LoreTrail CLI to DSH's MCP Manager. Reuse reviewed decisions and verify their source references without giving DSH write access to LoreTrail. The desktop application, standalone CLI and manual MCP imports continue to work unchanged.

## Agent-assisted setup (recommended)

After installing and opening/restarting the same DSH profile, ask its Agent **“/loretrail-setup help me configure LoreTrail”**. The installed bundle exposes an actual on-demand skill backed by [AGENTS.md](https://github.com/clickyotter/loretrail/blob/main/integrations/dsh/AGENTS.md), even while MCP is idle. Your Agent checks the local CLI and current profile, helps you choose the exact project, and (with your approval and normal Host permissions) applies only the LoreTrail profile row and verifies the resulting MCP connection. You personally run the one time-limited read-only CLI grant in your own terminal; the Agent must not grant itself access. No global instruction file is modified. If another project defines a same-named skill, DSH may prefer it; verify the installed guide before use. If the skill or profile edit tool is unavailable, follow the manual setup below.

## Install and connect

Target DSH: `0.3.0-rc.4`, `0.3.0-rc.5`, `0.4.0-rc.1` or `0.4.0-rc.2`, in a Web, Desktop or SDK profile with MCP Manager. These are explicit version targets, not a claim of completed real-device acceptance. Use the [LoreTrail 0.6.0 CLI](https://github.com/clickyotter/loretrail/releases/tag/v0.6.0) for your OS, extracted to a trusted fixed location. A DSH plugin does not install or build the Rust CLI. Linux is not shipped as a v0.6.0 release asset; with the official Rust toolchain (1.96 or newer), build the source checkout with `cargo build --locked -p session-cli --bin loretrail-cli` and point the plugin at `target/debug/loretrail-cli`.

From a reviewed clone of this repository, for example in an existing Web profile:

```sh
dsh plugin --profile web add .
dsh --profile web --dump-config
```

Use your actual profile name; for DSH Desktop you can install the reviewed Git repository/commit through its Plugins UI. Git installation uses the source bundle and needs no build hook; pin a reviewed commit when installing, and do not grant script permissions. No npm registry publication is implied.

Installation alone is deliberately idle. In your own terminal, create a limited, project-specific grant. For the synthetic demo:

```sh
/path/to/loretrail-cli --domain demo --project '上传服务' connect dsh --minutes 30
/path/to/loretrail-cli --domain demo --project '上传服务' status dsh
```

This existing CLI command generates a manual import fragment as a side effect. Do **not** import that fragment if using this bundle. If an existing `loretrail` MCP entry was already imported, remove or rename it yourself first (the manager rejects duplicate names; the bundle never overwrites it). For a custom data directory, pass the same absolute `--data-dir` in both commands and set `dataDir` below. On Windows, use the `.exe` path and PowerShell argument syntax.

In the profile's plugin settings or its own `cordis.patch.yml`, set the full configuration of the `loretrail-knowledge` row. If the patch is just an empty `[]`, replace that array; otherwise append the entry to the existing YAML list without deleting other settings. Example (replace paths with the actual local values):

```yaml
- id: loretrail-knowledge
  config:
    enabled: true
    executable: '/absolute/path/to/loretrail-cli'
    domain: demo
    project: '上传服务'
    dataDir: ''
```

Use single-quoted YAML paths on Windows, e.g. `C:\Tools\LoreTrail\loretrail-cli.exe`. A local DSH Host must be able to run the executable and reach the authorised index; a remote DSH Host cannot use your desktop's paths. Restart the profile after installing the bundle. On boot it registers `loretrail` via DSH's MCP Manager; it does not edit existing MCP entries or invoke a shell. In the DSH tool list, call the `loretrail_status` tool under that server and confirm the domain, project and permission before calling `search_knowledge` or `get_evidence`. DSH may qualify tool names with the server name. Default grants do not permit raw session search or quote text; opt into `--sessions` or `--quotes` separately through the CLI only if the project's policy allows it. No access grant is created by a plugin install or config edit. MCP Manager is a Host-wide service: use a separate DSH profile/Host for sensitive projects, because the grant is not bound to an individual DSH chat or Agent.

## Replace an existing pinned Git install

A Git pin change is not necessarily a package-version change. For example, the reviewed pin `8535340dd2e93a24115b5efd23738941fc557928` supports DSH rc.4/rc.5, while `3773bee491827dab311618f3be8c3f80993bbe73` adds rc.1 support; both report plugin version `0.1.0`. DSH 0.4.0-rc.1's experimental Discover update requires a strictly higher package version ([Host selection](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/boot/plugin-market/src/index.ts#L509-L543), [update guard](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/boot/plugin-manager/src/index.ts#L796-L812)). Do not expect Refresh or the displayed `0.1.0` to confirm this replacement. For rc.2, choose a reviewed full commit whose bundled `engines.dsh` explicitly includes `0.4.0-rc.2`; the older rc.1 pin is not compatible with rc.2. Replace the pin before upgrading on a still-compatible Host, or use the same remove/add procedure on the new Host with a reviewed compatible pin.

On the compatible old Host (e.g. rc.5), close the target profile, preserve its existing LoreTrail row, and use its actual profile name (here `web` is illustrative):

```sh
dsh plugin --profile web remove dsh-plugin-loretrail
dsh plugin --profile web add github:clickyotter/loretrail#3773bee491827dab311618f3be8c3f80993bbe73
```

Do not reset the profile, override engine checks, or grant script permissions. Check the installed dependency/lockfile for the exact new commit and its manifest's DSH range before restarting that same profile. Check the existing `loretrail-knowledge` row separately from the CLI grant: remove/add preserved both in a disposable Linux rc.5 SDK test, but other profiles and GUI paths are not guaranteed. If the row is missing, restore only its reviewed values with your approval; if access is expired or revoked, arrange a fresh explicit project-scoped grant yourself, not through the Agent. Use `loretrail_status` and a permitted knowledge lookup to verify the intended domain/project, with unrelated-project access denied. If you no longer want the connection, explicitly revoke the CLI grant as described below; removing a bundle is not revocation.

## Disconnect

Run the matching `loretrail-cli --domain <domain> --project <project> disconnect dsh` in your own terminal to revoke the grant. Set `enabled: false` or remove the bundle with `dsh plugin --profile web remove dsh-plugin-loretrail`. DSH withdraws the registered server on unload. Uninstalling the bundle alone does not revoke a separate CLI grant, and results already sent to an agent cannot be recalled. Keep project data and credentials private; host/model providers may receive content that you explicitly share.

This adapter does not scan history, modify knowledge, archive/delete sessions, invoke a model, open network ports or automatically obtain permission. See [CLI guide](https://github.com/clickyotter/loretrail/blob/main/docs/cli.md), [DSH bundle packaging](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.3.0-rc.4/docs/user/develop/basic/publish.md), and [MCP Manager registration contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.3.0-rc.4/packages/mcp/mcp-manager/README.md#registering-a-server-from-a-plugin).

## Verification

From the repository root, run `npm ci --ignore-scripts` and `npm test`. On Linux/macOS, with one of the targeted DSH versions available, run `python3 tools/check-dsh-bundle.py --dsh /path/to/dsh`. It packs, installs, boots, tests MCP discovery with a synthetic local executable, and removes the bundle in a disposable profile. This does not test the real LoreTrail binary or contact a model.

To exercise the real CLI through the DSH native tool registry (with a synthetic knowledge database, scoped grants, live revocation, disable and uninstall tests), run `python3 tools/check-dsh-real-cli.py --loretrail-cli /path/to/loretrail-cli --dsh /path/to/dsh`. Both programs must be trusted local executables. No model is invoked. This POSIX test is separate from Windows/macOS Desktop GUI acceptance.
