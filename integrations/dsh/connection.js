import path from 'node:path';

function validateText(value, label) {
  if (typeof value !== 'string' || !value.trim() || /[\x00-\x1f\x7f-\x9f]|\$\{/.test(value)) {
    throw new Error(`LoreTrail: set a literal ${label} without control characters or template expressions.`);
  }
}

// Only construct the read-only stdio command. Never auto-discover data, start a
// shell, grant access, store a token, write settings, or launch an executable here.
export function connection(config) {
  if (config.enabled !== true) return null;
  const { executable, domain, project, dataDir = '' } = config;
  validateText(executable, 'CLI executable path');
  if (!path.isAbsolute(executable) || !/^loretrail-cli(?:\.exe)?$/i.test(path.basename(executable))) {
    throw new Error('LoreTrail: set the absolute path to your trusted loretrail-cli executable.');
  }
  if (typeof domain !== 'string' || !/^[a-z0-9_-]{1,48}$/.test(domain)
      || /^(?:con|prn|aux|nul|com[0-9]|lpt[0-9])$/.test(domain)) {
    throw new Error('LoreTrail: choose a valid explicit domain (e.g. demo).');
  }
  validateText(project, 'project name');
  // Clap expects separate arguments, matching the existing `harness config dsh`
  // output. A leading hyphen cannot safely be a separate flag value.
  if (project.startsWith('-')) throw new Error('LoreTrail: project must not begin with a hyphen.');
  const args = ['--domain', domain, '--project', project];
  if (dataDir !== '') {
    validateText(dataDir, 'data directory');
    if (!path.isAbsolute(dataDir)) throw new Error('LoreTrail: data directory must be absolute.');
    args.push('--data-dir', dataDir);
  }
  args.push('harness', 'serve', 'dsh');
  return { transport: 'stdio', command: executable, args };
}

// DSH owns registration and cleanup as a Cordis lifecycle effect.
export function register(ctx, config) {
  const entry = connection(config);
  if (entry) ctx.mcpManager.register('loretrail', entry);
}
