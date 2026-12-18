// KWin script run by approve-dialog.sh: prints the caption of every window to
// kwin's log, so the approver can see whether the portal's dialog is open.
var captions = [];
workspace.windowList().forEach(function (window) {
    captions.push(window.caption);
});
print("WINDOWS-NOW " + captions.join(" ;; ") + " ;;");
