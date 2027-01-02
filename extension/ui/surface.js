import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import {setStyleClass} from './widgets.js';

const BLUR_RADIUS = 30;

// Rounds the blur to the surface's corners, which a clip can't.
const RoundedCorners = GObject.registerClass(
class HarborRoundedCorners extends Shell.GLSLEffect {
    _init() {
        super._init();
        this._size = this.get_uniform_location('size');
        this._radius = this.get_uniform_location('radius');
    }

    vfunc_build_pipeline() {
        this.add_glsl_snippet(Cogl.SnippetHook.FRAGMENT,
            'uniform vec2 size;\nuniform float radius;\n',
            `vec2 point = cogl_tex_coord_in[0].xy * size;
            vec2 nearest = clamp(point, vec2(radius), size - radius);
            cogl_color_out *= clamp(radius + 0.5 - distance(point, nearest), 0.0, 1.0);`,
            false);
    }

    setShape(width, height, radius) {
        this.set_uniform_float(this._size, 2, [width, height]);
        this.set_uniform_float(this._radius, 1, [radius]);
        this.queue_repaint();
    }
});

// Fills its parent without asking for room, so the screen-sized copy inside it can't grow the surface.
const Backdrop = GObject.registerClass(
class HarborBackdrop extends Clutter.Actor {
    vfunc_get_preferred_width() {
        return [0, 0];
    }

    vfunc_get_preferred_height() {
        return [0, 0];
    }
});

export const Surface = GObject.registerClass(
class HarborSurface extends St.Widget {
    _init(content) {
        super._init({
            style_class: 'harbor-surface harbor-solid',
            layout_manager: new Clutter.BinLayout(),
        });
        content.offscreen_redirect = Clutter.OffscreenRedirect.ON_IDLE;
        this.add_child(content);
        this._backdrop = null;
        this._power = Gio.PowerProfileMonitor.dup_default();
        this._power.connectObject('notify::power-saver-enabled', () => this._update(), this);
        this.connect('notify::mapped', () => this._update());
        this.connect('destroy', () => this._stopTracking());
    }

    _update() {
        const blurred = this.mapped && !this._power.power_saver_enabled;
        setStyleClass(this, 'harbor-solid', !blurred);
        if (blurred === !!this._backdrop)
            return;
        if (blurred) {
            this._backdrop = this._createBackdrop();
            this.insert_child_at_index(this._backdrop, 0);
        } else {
            this._stopTracking();
            this._backdrop.destroy();
            this._backdrop = null;
        }
    }

    // Blurs copies of the wallpaper and windows behind the surface. They are moved into place just
    // before each frame is drawn, so the blur never trails the surface.
    _createBackdrop() {
        const scene = new Clutter.Actor();
        const blur = new Clutter.Actor({clip_to_allocation: true});
        blur.add_child(scene);
        blur.add_effect(new Shell.BlurEffect({
            mode: Shell.BlurMode.ACTOR,
            radius: BLUR_RADIUS * St.ThemeContext.get_for_stage(global.stage).scale_factor,
        }));
        const corners = new RoundedCorners();
        const backdrop = new Backdrop({x_expand: true, y_expand: true, clip_to_allocation: true});
        blur.add_constraint(new Clutter.BindConstraint({
            source: backdrop, coordinate: Clutter.BindCoordinate.SIZE,
        }));
        backdrop.add_child(blur);
        backdrop.add_effect(corners);
        backdrop.connect('notify::size', () => {
            const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
            corners.setShape(backdrop.width, backdrop.height,
                this.get_theme_node().get_border_radius(St.Corner.TOPLEFT) / scale);
        });

        const copyAll = () => this._copyScene(scene);
        global.window_group.connectObject(
            'child-added', copyAll, 'child-removed', copyAll, this);
        global.display.connectObject('restacked', copyAll, this);
        copyAll();
        global.stage.connectObject('before-paint', () => {
            const [x, y] = backdrop.get_transformed_position();
            if (scene.translation_x !== -x || scene.translation_y !== -y)
                scene.set_translation(-x, -y, 0);
        }, this);
        return backdrop;
    }

    // A copy of the whole window group draws nothing, so each wallpaper and window is copied in
    // stacking order. Hidden ones (minimised, or on another workspace) are left out.
    _copyScene(scene) {
        scene.destroy_all_children();
        for (const child of global.window_group.get_children()) {
            if (!(child instanceof Meta.BackgroundGroup)) {
                scene.add_child(copyOf(child));
                continue;
            }
            child.disconnectObject(this);
            child.connectObject('child-added', () => this._copyScene(scene),
                'child-removed', () => this._copyScene(scene), this);
            for (const background of child.get_children())
                scene.add_child(copyOf(background));
        }
    }

    _stopTracking() {
        for (const source of [global.stage, global.display, global.window_group,
            ...global.window_group.get_children()])
            source.disconnectObject(this);
    }
});

function copyOf(source) {
    const copy = new Clutter.Clone({source});
    copy.add_constraint(new Clutter.BindConstraint({
        source, coordinate: Clutter.BindCoordinate.POSITION,
    }));
    source.bind_property('visible', copy, 'visible', GObject.BindingFlags.SYNC_CREATE);
    return copy;
}
