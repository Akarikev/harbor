import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {setStyleClass} from './widgets.js';

const OFFERED = 'bms-popup-blur-target';
const ACCEPTED = 'bms-popup-blurred';

export const Surface = GObject.registerClass(
class HarborSurface extends St.Widget {
    _init(content) {
        super._init({
            style_class: 'harbor-surface harbor-solid',
            layout_manager: new Clutter.BinLayout(),
        });
        content.offscreen_redirect = Clutter.OffscreenRedirect.ON_IDLE;
        this.add_child(content);
        this._power = Gio.PowerProfileMonitor.dup_default();
        this._power.connectObject('notify::power-saver-enabled', () => this._offerBlur(), this);
        this.connect('parent-set', () => this._offerBlur());
    }

    _offerBlur() {
        this._offered?.destroy();
        this._offered = null;
        setStyleClass(this, 'harbor-solid', true);
        if (!this.get_parent() || this._power.power_saver_enabled)
            return;
        this._offered = new St.Widget({
            style_class: `harbor-offered ${OFFERED}`, x_expand: true, y_expand: true,
        });
        this._offered.connect('notify::style-class', offered =>
            setStyleClass(this, 'harbor-solid', !offered.has_style_class_name(ACCEPTED)));
        this.insert_child_at_index(this._offered, 0);
    }
});
