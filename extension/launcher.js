import Gio from 'gi://Gio';

const NAME = 'io.harbor.app';
const PATH = '/io/harbor/app';
const APPLICATION = `<node><interface name="org.freedesktop.Application">
  <method name="Activate"><arg type="a{sv}" direction="in"/></method>
</interface></node>`;

export class Launcher {
    constructor(open) {
        this._object = Gio.DBusExportedObject.wrapJSObject(APPLICATION, {Activate: open});
        this._object.export(Gio.DBus.session, PATH);
        this._owner = Gio.DBus.session.own_name(NAME, Gio.BusNameOwnerFlags.NONE, null, null);
    }

    destroy() {
        Gio.DBus.session.unown_name(this._owner);
        this._object.unexport();
    }
}
