// Records clips as scripts/quality-record.ts does (same arguments, same output), with the clips of
// scripts/quality-hang-clips.ts besides its own.
//
//   node_modules/.bin/tsx scripts/quality-hang-record.ts <package dir> <out dir> [--clips demo,stop-long] [...]
//
// A clip already recorded in <out dir> is not recorded again (the recorder's rule): after a change to the player,
// record into a new directory.

import process from 'node:process'
import { ALL_CLIPS } from './quality-hang-clips'
import { parseArgs, recordClips } from './quality-record'

async function main(): Promise<void> {
  const args = parseArgs(process.argv.slice(2))
  const clips = args.clips ? ALL_CLIPS.filter(c => args.clips!.includes(c.name)) : ALL_CLIPS
  const unknown = (args.clips ?? []).filter(n => !clips.some(c => c.name === n))
  if (unknown.length > 0) throw new Error(`no clip named ${unknown.join(', ')} (there are ${ALL_CLIPS.map(c => c.name).join(', ')})`)
  await recordClips(args, clips)
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error)
  process.exit(1)
})
