import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const NAME = 'io.harbor.Service';
const PATH = '/io/harbor/Service';
const LIST_REPLY = '(a(qasbsutssstb)a(dt))';
const KILL_REPLY = '(a(uts))';
const LIST_TIMEOUT = 5000;
const KILL_TIMEOUT = 10000;

export class Service {
    constructor() {
        this._portsReply = null;
        this._ports = [];
    }

    async list(cancellable) {
        const reply = await call('List', null, LIST_REPLY, LIST_TIMEOUT, cancellable);
        const portsReply = reply.get_child_value(0);
        if (!this._portsReply?.equal(portsReply)) {
            this._portsReply = portsReply;
            this._ports = portsReply.recursiveUnpack().map(toPort);
        }
        const usage = reply.get_child_value(1).recursiveUnpack();
        return {ports: this._ports, usage: usage.map(([cpu, memory]) => ({cpu, memory}))};
    }

    async kill(ports, force, cancellable) {
        const processes = new Map(ports.map(port => [port.process, [port.pid, port.startTime]]));
        const parameters = new GLib.Variant('(a(ut)b)', [[...processes.values()], force]);
        const reply = await call('Kill', parameters, KILL_REPLY, KILL_TIMEOUT, cancellable);
        const [outcomes] = reply.recursiveUnpack();
        return new Map(outcomes.map(
            ([pid, startTime, outcome]) => [processKey(pid, startTime), outcome]));
    }
}

function call(method, parameters, replyType, timeout, cancellable) {
    return new Promise((resolve, reject) => {
        Gio.DBus.session.call(
            NAME, PATH, NAME, method, parameters, new GLib.VariantType(replyType),
            Gio.DBusCallFlags.NONE, timeout, cancellable,
            (connection, result) => {
                try {
                    resolve(connection.call_finish(result));
                } catch (error) {
                    reject(error);
                }
            });
    });
}

function processKey(pid, startTime) {
    return `${pid}/${startTime}`;
}

function toPort([
    port, addresses, own, owner, pid, startTime, name, command, path, started, isProtected,
]) {
    const process = processKey(pid, startTime);
    return {
        port, addresses, own, owner, pid, startTime, name, command, path, started, process,
        isProtected, id: `${port}/${process}/${owner}`,
        stoppable: own && pid !== 0 && !isProtected,
    };
}

export function isMissing(error) {
    return error.matches(Gio.DBusError, Gio.DBusError.SERVICE_UNKNOWN);
}

export function isScanFailure(error) {
    return Gio.DBusError.get_remote_error(error) === `${NAME}.Error.ScanFailed`;
}

export function isCancelled(error) {
    return error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED);
}
