import Clutter from 'gi://Clutter';

export const MOTION = {duration: 190, mode: Clutter.AnimationMode.EASE_OUT_QUAD};

const latest = new WeakMap();

export function reveal(actor, shown, {onDone, ...changes} = {}) {
    const from = actor.visible ? actor.height : 0;
    const run = {};
    latest.set(actor, run);
    actor.remove_all_transitions();
    actor.set({visible: true, height: -1});
    const height = shown ? naturalHeight(actor) : 0;
    actor.height = from;
    actor.ease({
        ...MOTION,
        ...changes,
        height,
        onStopped: () => {
            if (latest.get(actor) !== run)
                return;
            latest.delete(actor);
            actor.set({...changes, visible: shown, height: -1});
            onDone?.();
        },
    });
}

export function naturalHeight(actor) {
    return Math.ceil(actor.get_preferred_height(-1)[1]);
}
