# windows x86 air publishing

an air profile builds a complete windows folder from linked q1s scenes. the captive adobe air runtime executes the original actionscript and loads the native extensions. the air descriptor controls the initial window, application id and save location. qir window, runtime and platform settings do not apply to this profile.

## project files

- use **q0build.exe --import-swf input scenes** to import a directory into a new scene tree. a single swf and a new q1s path work too.
- keep each q1s beside its matching qflash. edit the q1s in q0editor. the qflash contains the original swf and import metadata needed for publishing. an unchanged q1s publishes the source bytes intact.
- put the captive air runtime, application descriptor, native extensions and media under **resources**. keep the original relative directory structure. exclude the game's launcher exe and the swfs listed in the index. extension libraries stay under **META-INF/AIR/extensions**.
- create **movies.json** with every published swf path relative to the application folder, including the entry referenced by the descriptor. for example, use the array below.

~~~json
["entry.swf", "data/01/room.swf"]
~~~

## build profile

save a profile such as **game.q0build** beside the scenes and resources directories. paths resolve against the profile's directory. absolute source paths also work.

~~~json
{
  "movie": "scenes/data/01/room.q1s",
  "air": {
    "resources": "resources",
    "scenes": "scenes",
    "index": "movies.json",
    "executable": "game.exe"
  },
  "manifest": {
    "app": {
      "name": "game",
      "id": "org.example.game",
      "version": "1.0.0"
    }
  },
  "output": {
    "folder": "build",
    "verify": true,
    "checksums": true,
    "keep_log": true,
    "open_folder": false
  }
}
~~~

the optional **air.code_sha256** field pins the expected sha-256 of the raw pe **.text** section. **icon** accepts a png path. the builder makes a launcher from the runtime's **CaptiveAppEntry.exe**, writes the icon and file details, and checks the code and entry point.

open the profile in q0build or run **q0build.exe --build game.q0build**. choose a separate, empty output directory. subsequent builds recognize the **.q0build-air** marker and replace published files there. keep the complete application folder together. **output.zip** creates an archive of the application and its media.

check **build-log.txt** for individual scene results and **SHA256SUMS.txt** for package hashes. the build checks file integrity. it does not launch the game or test gameplay.

## editing

open the profile in q0editor. **movie** picks the first editable q1s and must match a path in the index with the extension changed to q1s. omitting it selects the first indexed movie. the air descriptor still selects the movie that runs at startup.

use the scene selector to search the index or step through it with the arrows. each movie opens in a document tab with its own undo history. save each changed tab in place before building. the q0build button opens the same profile using q0build.exe beside q0editor.exe. the editor previews imported art and timelines. actionscript runs in the published application.

the publisher can update the stage bounds, frame rate, existing opaque stage background, and bitmaps that keep their asset ids. existing placements on the main timeline and on imported movie clips support translation, scale, rotation, skew and opacity. a hidden regular layer publishes with zero opacity. scripts and hit areas can still act on it. mask opacity cannot change clipping. display names, locks and library folders stay local to the editor.

preserve the original timelines, symbols, instance bindings, media ids and code. the publisher rejects unsupported changes such as new keys, new vector art, edits inside generated shapes, filter changes or q0lang scripts. an air build retains the source bytecode. verify behavior in the target application after edits, especially when actionscript changes the same properties. the publisher does not re-sign modified files.
