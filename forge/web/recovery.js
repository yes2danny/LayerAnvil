// The studio has a different localhost port each launch. Keep recovery projects
// with the local app, independent of the browser origin and the user's originals.
export async function recovery(action, slot, project, session) {
  const response = await fetch("/recovery", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ action, slot, project, session }),
  });
  if (!response.ok) throw Error((await response.text()).slice(0, 200));
  return response.json();
}

const session = crypto.randomUUID();
let queue = Promise.resolve();

function write(action, slot, project, id = session) {
  // Serialize writes from this tab so a slower save can't revive a canceled draft.
  queue = queue
    .then(() => recovery(action, slot, project, id))
    .catch(() => {
      let warning = document.getElementById("recoveryError");
      if (!warning) {
        warning = document.createElement("div");
        warning.id = "recoveryError";
        warning.role = "alert";
        document.body.prepend(warning);
      }
      warning.textContent =
        "Could not update local recovery. Use Save project to keep your work.";
    });
}
export function autosave(project) {
  write("save", project.kind || "orbit", structuredClone(project));
}
export function colorDraft(project) {
  const id = crypto.randomUUID();
  let timer,
    written = false;
  function clear() {
    clearTimeout(timer);
    if (written) write("discard", "color", undefined, id);
    written = false;
  }
  return {
    update(regionPaints) {
      clearTimeout(timer);
      if (!regionPaints) return clear();
      timer = setTimeout(() => {
        written = true;
        write(
          "save",
          "color",
          { ...project, settings: { ...project.settings, regionPaints } },
          id,
        );
      }, 450);
    },
    close: clear,
  };
}
