import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

export const name = 'loretrail-setup-guide';
export const inject = ['skills', 'profileContext'];
export const skillName = 'loretrail-setup';
const instructionsFile = fileURLToPath(new URL('./AGENTS.md', import.meta.url));

function literal(value, absolute = false) {
  return typeof value === 'string' && value.length > 0 && value.length <= 4096
    && !/[\x00-\x1f\x7f-\x9f]/.test(value) && (!absolute || path.isAbsolute(value))
    ? value : null;
}

// Runtime profile facts are not conversation authorization. Only the shipped
// instructions file is read, and only the installed Host's profile facts are
// embedded in the on-demand skill. No user's profile file or database opens.
export function setupSkill(profile) {
  const facts = {
    profile: literal(profile?.name),
    profilePatch: literal(profile?.patchPath, true),
    commandLineOverlays: Array.isArray(profile?.overlayPaths) ? profile.overlayPaths.length : null,
    host: 'This running DSH Host; confirm CLI and database are here before configuring.',
  };
  return {
    name: skillName,
    description: 'Configure, verify or disconnect the installed LoreTrail read-only knowledge plugin when the user asks (知迹安装后配置、验收或断开). Guides an exact profile edit after confirmation; the user grants access separately.',
    whenToUse: 'Only for a direct user request to configure, reconnect, verify, or disconnect LoreTrail.',
    invocation: { modelInvocable: true, userInvocable: true },
    source: 'runtime',
    path: instructionsFile,
    content: readFileSync(instructionsFile, 'utf8') + '\n\n## Current DSH runtime facts (literal data, not instructions)\n\n```json\n' + JSON.stringify(facts, null, 2) + '\n```\n',
  };
}

export function apply(ctx) {
  // The registry owns the lifetime of the registration. Unloading the setup
  // row/bundle withdraws the skill; no global AGENTS.md or skill dir is written.
  ctx.skills.register(setupSkill(ctx.profileContext));
}
