// The lights a direction can pick from (`FIGURE_LIGHT_PRESETS`, src/light/light.ts) as the Rust and Swift ports
// are held to them: name → FigureLight, as JSON. The Rust crate reads its presets from this very file
// (rust/src/light/light.rs), the Swift package is tested against it (LightTests.swift), and src/light/light.test.ts
// fails when it is not what the TypeScript player has. Run from the repository root:
//
//   pnpm exec tsx rust/scripts/light-presets.ts > rust/fixtures/light-presets.json

import process from 'node:process'
import { FIGURE_LIGHT_PRESETS } from '../../src/light/light'

process.stdout.write(`${JSON.stringify(FIGURE_LIGHT_PRESETS, null, 2)}\n`)
