// Loads the modelled (3D) gesture arm's code when a package first needs it. Readying such an arm (readySteps, run
// sliced while the outfit shown goes on being drawn) waits here once; after that the code is at hand, and readying
// any arm again does not wait.

type Arm3DRuntime = typeof import('./arm3dRuntime')

let runtime: Arm3DRuntime | undefined
let loading: Promise<Arm3DRuntime> | undefined
let importRuntime = (): Promise<Arm3DRuntime> => import('./arm3dRuntime')

/** The modelled arm's code, if it has been loaded. */
export function arm3DRuntime(): Arm3DRuntime | undefined {
  return runtime
}

/**
 * Loads the modelled arm's code, once. A failed load is forgotten, so a later package asks again; a step waiting on
 * it raises its arm flat, as with any arm that cannot be modelled.
 */
export function loadArm3DRuntime(): Promise<Arm3DRuntime> {
  loading ??= importRuntime().then(
    (module) => (runtime = module),
    (error: unknown) => {
      loading = undefined
      throw error
    },
  )
  return loading
}

/**
 * For tests: forgets the loaded code and loads it with `load` from now on (a slow or failing chunk), until the
 * returned function puts the module's own import back. Not part of any entry.
 */
export function replaceArm3DRuntimeImport(load: () => Promise<Arm3DRuntime>): () => void {
  const own = importRuntime
  importRuntime = load
  runtime = undefined
  loading = undefined
  return () => {
    importRuntime = own
    runtime = undefined
    loading = undefined
  }
}
