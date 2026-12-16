# native games with separate rooms

a windows qir game can load a project when the player enters a room. the executable includes the opening movie and a list of allowed room names with checksums. only one additional project needs to be packaged at a time.

save a profile beside the source directories. a multi-file profile resolves relative paths from the profile's directory and keeps them relative on save.

~~~json
{
  "movie": "rooms/1_01.q1s",
  "rooms": ["rooms/1_01.q1s", "rooms/1_02.q1s", "shared/hall.q1s"],
  "manifest": {
    "app": {"name": "Garden", "id": "org.example.garden", "version": "1.0.0"}
  },
  "output": {
    "folder": "build",
    "pattern": "{name}",
    "verify": true,
    "checksums": true,
    "open_folder": false
  }
}
~~~

in q0build use **Project → Native rooms → Add rooms** or edit the list in the profile. include the opening movie in the list to return to it during the game. each name comes from the q1s filename without the extension. use 1–96 ascii letters, digits, underscores or hyphens. filenames must be unique even when ignoring case. embed external dependencies in q0editor.

~~~text
import q0.scene
q0scene.switch! "1_02"
~~~

run **q0build.exe --build game.q0build** or press **Build** in q0build. use a current q0runtime with room support. choose a separate output directory for each game, and keep the executable beside the generated **rooms** folder. a rebuild replaces the generated files and preserves unrelated files. the runtime can only use rooms in its current manifest.

the example produces **build/Garden.exe**, **build/rooms/1_01.q0s**, **build/rooms/1_02.q0s** and **build/rooms/hall.q0s**. verification parses every packed project and compares it with the editor source. checksums cover the application and room files. enabling **output.zip** includes the rooms in each application archive. publishing uses native q1s projects only and requires no companion source files.
