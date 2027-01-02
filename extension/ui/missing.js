import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {openUri} from './desktop.js';
import {makeVertical} from './widgets.js';

const RELEASES = 'https://github.com/Akarikev/harbor/releases';

export const Missing = GObject.registerClass(
class HarborMissing extends St.BoxLayout {
    _init(closeMenu) {
        super._init({style_class: 'harbor-missing', x_expand: true});
        makeVertical(this);
        const centre = {x_align: Clutter.ActorAlign.CENTER};

        this.add_child(new St.Label({
            style_class: 'harbor-heading', text: "Harbor's service isn't installed", ...centre,
        }));

        const text = new St.Label({
            style_class: 'harbor-missing-text',
            text: 'It finds your ports. Install the Harbor package again, then open this menu.',
            ...centre,
        });
        text.clutter_text.line_wrap = true;
        this.add_child(text);

        const link = new St.Button({
            style_class: 'harbor-link', label: 'Download Harbor', can_focus: true, ...centre,
        });
        link.connect('clicked', () => {
            openUri(RELEASES);
            closeMenu();
        });
        this.add_child(link);
    }
});
