// The part of Skydive Linux inside KWin, the only one that knows where the windows are. KWin gives scripts no way to be called,
// so this one asks for work and the answer waits until there is some: `Next(result of the last)` gives the next thing to do.
// All decisions are made outside; here is only what was asked. @NAME@ is the connection of the program that loaded it.
const NAME = "@NAME@", PATH = "/io/github/skydive_linux/KWin", INTERFACE = "io.github.skydive_linux.KWin";

const box = r => [r.x, r.y, r.width, r.height];

function isShown(w) {
    return !w.minimized && !w.hidden && w.frameGeometry.width > 1 && w.frameGeometry.height > 1
        && (w.onAllDesktops || w.desktops.indexOf(workspace.currentDesktop) >= 0)
        && (w.activities.length === 0 || w.activities.indexOf(workspace.currentActivity) >= 0);
}

/** 0 normal, 1 desktop, 2 dock, 3 dialog, 4 modal dialog, from 8 on what is not a window for the person. */
function kind(w) {
    if (w.desktopWindow) return 1;
    if (w.dock) return 2;
    if (w.splash) return 8;
    if (w.dropdownMenu) return 9;
    if (w.popupWindow || w.popupMenu || w.appletPopup) return 10;
    if (w.tooltip) return 11;
    if (w.notification || w.criticalNotification || w.onScreenDisplay) return 12;
    if (w.comboBox) return 13;
    if (w.dndIcon) return 14;
    if (w.toolbar) return 5;
    if (w.menu) return 6;
    // On Wayland a dialog is a window that belongs to another one.
    if (w.dialog || w.transient) return w.modal ? 4 : 3;
    if (w.utility) return 7;
    return w.normalWindow ? 0 : 15;
}

/** What its program counts from: the inside of the title bar KWin draws, or the shadow the program draws around itself. */
function surface(w) {
    const frame = w.frameGeometry, client = w.clientGeometry;
    return client.height < frame.height || client.width < frame.width ? client : w.bufferGeometry;
}

function find(id) {
    const found = workspace.stackingOrder.filter(w => String(w.internalId) === id)[0];
    if (!found) throw new Error("No such window");
    return found;
}

function active() {
    if (!workspace.activeWindow) throw new Error("No window in front");
    return workspace.activeWindow;
}

const WORK = {
    /** Every window, the one in front first, with the screens and the mouse, all at the same instant. */
    windows() {
        const main = workspace.screenOrder.length ? workspace.screenOrder[0] : workspace.activeScreen;
        return {
            windows: workspace.stackingOrder.slice().reverse().map(w => ({
                id: String(w.internalId), pid: w.pid, title: w.captionNormal, kind: kind(w), app: w.desktopFileName, wmClass: w.resourceClass,
                frame: box(w.frameGeometry), surface: box(surface(w)), focused: w.active, shown: isShown(w), x11: String(w).indexOf("X11Window") >= 0,
            })),
            screens: workspace.screens.map(s => ({
                name: s.name, frame: box(s.geometry), primary: s === main, scale: s.devicePixelRatio,
            })),
            pointer: [workspace.cursorPos.x, workspace.cursorPos.y],
        };
    },

    activate(a) { workspace.activeWindow = find(a.id); },

    /** False when there was nothing to take out. */
    fullScreen(a) {
        const w = find(a.id);
        if (!a.on && !w.fullScreen) return false;
        if (!a.ask) w.fullScreen = a.on;
        return true;
    },

    toScreen(a) {
        const screen = workspace.screens.filter(s => s.name === a.screen)[0];
        if (!screen) throw new Error("No such screen");
        workspace.sendClientToScreen(find(a.id), screen);
    },

    close(a) { find(a.id).closeWindow(); },
    minimize() { active().minimized = true; },
    maximize() { active().setMaximize(true, true); },
    halfLeft() { workspace.slotWindowQuickTileLeft(); },
    halfRight() { workspace.slotWindowQuickTileRight(); },
    showDesktop() { workspace.slotToggleShowDesktop(); },
};

function next(result) {
    callDBus(NAME, PATH, INTERFACE, "Next", result, text => {
        let answer = "";
        if (text) {
            try {
                const asked = JSON.parse(text), value = WORK[asked.work](asked.with || {});
                answer = JSON.stringify({id: asked.id, value: value === undefined ? null : value});
            } catch (e) {
                answer = JSON.stringify({id: Number((/"id":(\d+)/.exec(text) || [0, 0])[1]), problem: String(e.message || e)});
            }
        }
        next(answer);
    });
}
next("");
