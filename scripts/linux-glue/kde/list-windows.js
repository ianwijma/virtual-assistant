// KWin script run by approve-dialog.sh: prints the caption of every window to
// kwin's log, so the approver can see whether the portal's dialog is open. It
// also makes the dialog the active window, so the Return that approves it does
// not go to the app's own window (the real client has one open).
var captions = [];
workspace.windowList().forEach(function (window) {
    captions.push(window.caption);
    if (window.caption === "Global Shortcuts Requested") {
        workspace.activeWindow = window;
    }
});
print("WINDOWS-NOW " + captions.join(" ;; ") + " ;;");
