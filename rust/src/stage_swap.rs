//! A package taken in place of the live one (stage.ts `commitSwap`, playerSwap.ts): what of her body goes on moving as
//! it was, the next package's stage taking it from the last one's.

use super::Stage;

impl Stage {
    /// Takes from `last`, the stage of the package this one replaces, what the TypeScript stage keeps across a swap:
    /// what its body, face and stage hold themselves (her torso's turn, her posture's rise and pitch, her arms'
    /// pendulums and their choreography, her head's volume, her head ball's coming in, her breath's weight, her chest's
    /// spring, her jaw, her brows' show through her hair, her irises' rebound), at her size and from where her
    /// shoulders, chest and chin are. What it measures anew with the package starts at rest: her sleeves' volumes, her
    /// closed eyes' pick, her mouths' handoff, her gesture arms; her skirt, knees and parts' sway where her pose holds
    /// them, and her hair and her pieces' and earrings' swing hanging still from where her first step finds them.
    pub(crate) fn carry_on(&mut self, last: &Stage) {
        self.torso = last.torso.clone();
        self.posture = last.posture.clone();
        // The TypeScript body's one set of pendulums and choreography, a bust's arms or a standing figure's alike.
        let was = last.arms.as_ref().or(last.body.as_ref().map(|body| body.arms()));
        let arms = match (&mut self.arms, &mut self.body) {
            (Some(arms), _) => Some(arms),
            (None, Some(body)) => Some(body.arms_mut()),
            (None, None) => None,
        };
        if let (Some(arms), Some(was)) = (arms, was) {
            arms.carry_on(was);
        }
        // A standing figure's sleeves (her `body`'s) start from where her bones are posed.
        self.volumes.carry_on(&last.volumes, self.body.is_some());
        self.activation = last.activation;
        self.breath = last.breath;
        if let (Some(chest), Some(was)) = (&mut self.chest, &last.chest) {
            chest.carry_on(was);
        }
        self.jaw = last.jaw;
        self.brows = last.brows;
        self.rebound = last.rebound.clone();
        // What else of her is made anew does not start at rest, or as drawn, to be flung toward where the pose she is
        // taken in holds it: her skirt, knees and parts' sway settle there for her next two steps, her hair and what
        // hangs from her hang still from her first (bodyFrames.ts `bind`, `moved`).
        if let Some(body) = &mut self.body {
            body.settle_next();
        }
        self.hangs_still = true;
    }
}
