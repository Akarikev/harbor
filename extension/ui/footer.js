import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import St from 'gi://St';

export const Footer = GObject.registerClass(
class HarborFooter extends St.BoxLayout {
    _init(quit) {
        super._init({style_class: 'harbor-footer', x_expand: true});
        const button = new St.Button({
            style_class: 'harbor-quit',
            label: 'Quit',
            can_focus: true,
            x_expand: true,
            x_align: Clutter.ActorAlign.END,
        });
        button.connect('clicked', quit);
        this.add_child(button);
    }
});
