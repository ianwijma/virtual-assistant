"""Prints the name of what has the focus in Sway."""
import json
import subprocess

tree = json.loads(subprocess.check_output(["swaymsg", "-t", "get_tree", "-r"]))


def focused(node):
    if node.get("focused"):
        return node.get("name")
    for child in node.get("nodes", []) + node.get("floating_nodes", []):
        name = focused(child)
        if name is not None:
            return name
    return None


print(focused(tree))
