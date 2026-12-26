import Schema from '@deepseek-ai/schemastery';
import { register } from './connection.js';

export const name = 'loretrail-knowledge';
export const inject = ['mcpManager'];
export const Config = Schema.object({
  enabled: Schema.boolean().default(false).description('Connect only after granting the intended project in LoreTrail.'),
  executable: Schema.string().default('').description('Absolute path to the trusted LoreTrail CLI executable.'),
  domain: Schema.string().default('').description('Explicit LoreTrail data domain, e.g. demo.'),
  project: Schema.string().default('').description('Exact project name from LoreTrail CLI projects.'),
  dataDir: Schema.string().default('').description('Optional absolute custom data root; must match the grant.'),
});

export function apply(ctx, config) {
  register(ctx, config);
}
