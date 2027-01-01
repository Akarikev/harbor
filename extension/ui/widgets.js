import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import Pango from 'gi://Pango';
import St from 'gi://St';

export const CENTRED = {y_align: Clutter.ActorAlign.CENTER};

export function makeVertical(box) {
    if ('orientation' in St.BoxLayout.prototype)
        box.orientation = Clutter.Orientation.VERTICAL;
    else
        box.vertical = true;
}

export function column(params) {
    const box = new St.BoxLayout(params);
    makeVertical(box);
    return box;
}

export function plainBox(orientation, params) {
    return new Clutter.Actor({
        layout_manager: new Clutter.BoxLayout({orientation}),
        ...params,
    });
}

export function monospace(params) {
    const settings = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
    const font = Pango.FontDescription.from_string(settings.get_string('monospace-font-name'));
    return new St.Label({style: `font-family: "${font.get_family()}", monospace;`, ...params});
}

export function icon(directory, name, params) {
    const file = directory.get_child('icons').get_child(`${name}-symbolic.svg`);
    return new St.Icon({gicon: new Gio.FileIcon({file}), ...params});
}

export function iconButton(directory, name, label, onClick) {
    const button = new St.Button({
        style_class: 'harbor-icon-button',
        child: icon(directory, name, {style_class: 'harbor-icon'}),
        accessible_name: label,
        can_focus: true,
        ...CENTRED,
    });
    button.connect('clicked', onClick);
    return button;
}

function pill(label, styleClass, onClick) {
    const button = new St.Button({
        style_class: `harbor-pill ${styleClass}`,
        label,
        can_focus: true,
        ...CENTRED,
    });
    button.connect('clicked', onClick);
    return button;
}

export function stopPill(onClick) {
    return pill('Stop', 'harbor-stop', onClick);
}

export function forceStopPill(onClick) {
    return pill('Force stop', 'harbor-force', onClick);
}

export function setText(label, text) {
    if (label.text !== text)
        label.text = text;
}

export function setStyleClass(widget, name, enabled) {
    if (enabled)
        widget.add_style_class_name(name);
    else
        widget.remove_style_class_name(name);
}
