import Gio from 'gi://Gio';
import St from 'gi://St';

export function copy(text) {
    St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
}

export function openUri(uri) {
    Gio.AppInfo.launch_default_for_uri_async(
        uri, global.create_app_launch_context(0, -1), null, (_source, result) => {
            try {
                Gio.AppInfo.launch_default_for_uri_finish(result);
            } catch (error) {
                logError(error, `Could not open ${uri}`);
            }
        });
}
