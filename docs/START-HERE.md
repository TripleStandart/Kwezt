# Kwezt: setting up the repo and the Claude project

About 15 minutes. You need: a GitHub account, and these files from Claude:
`00-PROJECT-INSTRUCTIONS.md`, `README.md`, `.gitignore`, `START-HERE.md`.

## Part A: GitHub repo

1. Open https://github.com/new in your browser.
   *You see:* the "Create a new repository" form.
2. In **Repository name**, type `kwezt`.
   *You see:* a green check saying the name is available. (A red warning means you already have a repo
   with that name; pick `kwezt-app` instead.)
3. In **Description**, paste: `Every task a quest. Every quest pays.`
4. Choose **Private** for now (you can make it public later).
5. Leave "Add a README", ".gitignore" and "license" **unticked**, because you'll upload your own.
6. Click **Create repository**.
   *You see:* an almost empty page with "Quick setup" instructions.
7. Click the link **uploading an existing file**.
8. Drag `README.md` and `.gitignore` into the page.
   On Linux Mint the file picker hides files that start with a dot: press **Ctrl+H** to show `.gitignore`.
   *You see:* both file names listed under the drop area.
9. In **Commit changes**, type `Initial README and .gitignore` and click **Commit changes**.
   *You see:* the repo front page showing the README with the "Every task a quest" headline.
10. Copy the repo's address from your browser (for example `https://github.com/yourname/kwezt`).

## Part B: Claude project

1. In Claude, create a **new Project** and name it `Kwezt`.
2. As the project description, paste: `Standalone reward/punishment app for tasks and habits (successor of Taskbound).`
3. Open `00-PROJECT-INSTRUCTIONS.md` in a text editor, select everything (**Ctrl+A**) and copy it.
4. Paste it into the project's **instructions** field.
5. In what you just pasted, replace `<my-user>` with your GitHub user name (from step A10). Save.
6. Open the design doc: https://claude.ai/artifact/RjQ32r8TwyvSVMycaNg1AN
   Use the doc's **Export** menu (under its title) and choose **Markdown**.
   *You get:* a `.md` file download.
7. Rename that file to `01-design-doc.md`.
8. Add `01-design-doc.md`, `README.md` and `START-HERE.md` to the project's knowledge files.
   *You see:* three files listed in the project.
9. Optional: if Claude offers to connect a GitHub repo to the project, connect `kwezt`.

## Part C: first chat in the new project

Start a chat in the Kwezt project and send:

> Let's start. First the three open decisions in the design doc (real-money stakes, Android distribution,
> platform order), then plan spike 1: Godot on my Android phone with a native quick-capture tile.

*You should get:* questions about the open decisions, then numbered steps for the first spike.

## What stays in the old Taskbound project

The Vintage Story, Luanti and Minecraft mods stay in the Taskbound project. Later they'll connect to
Kwezt through the Hub SDK (Tier 3), so nothing there is wasted.
