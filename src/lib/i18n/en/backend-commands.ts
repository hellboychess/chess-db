// Section du catalogue anglais : messages du Rust (commands), voir backend.ts et ../README.md (traduction de ../fr/backend-commands.ts).

import type { Translation } from "../types";
import type { backend_commands as fr } from "../fr/backend-commands";

export const backend_commands = {
  "backend.cmd.importBusy":
    "An import is running in this database; try again when it has finished.",
  "backend.cmd.indexMissing":
    "The position index of this database has not been built yet.",
  "backend.cmd.nothingToPaste":
    "The clipboard does not contain a game (copy a game or some PGN text).",
  "backend.cmd.baseBusy":
    "The database is busy with another task; try again in a moment.",
  "backend.cmd.oldFormat":
    "This database was in an old format (version {version}). It has been set aside in “{path}”; re-import your PGN files to get back your games with their comments and variations.",
  "backend.cmd.baseNotFound": "The database “{path}” was not found.",
  "backend.cmd.openFailed": "Cannot open “{path}”: {error}",
  "backend.cmd.libraryWriteFailed":
    "Cannot save the list of databases: {error}",
  "backend.cmd.windowClosed": "This window has been closed.",
  "backend.cmd.importInterrupted": "Import task interrupted: {error}",
  "backend.cmd.invalidPosition": "Invalid position: {error}",
  "backend.cmd.saveFailed": "Cannot save: {error}",
  "backend.cmd.gameNotFoundAfterSave":
    "Game {game} not found after saving.",
  "backend.cmd.saveInterrupted": "Saving interrupted: {error}",
  "backend.cmd.deleteFailed": "Cannot delete: {error}",
  "backend.cmd.deleteInterrupted": "Deletion interrupted: {error}",
  "backend.cmd.clipboardWriteFailed":
    "Cannot write to the clipboard: {error}",
  "backend.cmd.clipboardUnavailable": "Clipboard unavailable: {error}",
  "backend.cmd.clipboardReadFailed":
    "Cannot read the clipboard: {error}",
  "backend.cmd.gameError": "Game {game}: {error}",
  "backend.cmd.noGamesToCopy": "No game to copy.",
  "backend.cmd.copyInterrupted": "Copy interrupted: {error}",
  "backend.cmd.pgnUnreadable": "Unreadable PGN: {error}",
  "backend.cmd.pasteFailed": "Cannot paste: {error}",
  "backend.cmd.copiedReadFailed":
    "Cannot read the copied games: {error}",
  "backend.cmd.pasteInterrupted": "Paste interrupted: {error}",
  "backend.cmd.writeFailed": "Cannot write “{path}”: {error}",
  "backend.cmd.exportInterrupted": "Export interrupted: {error}",
  "backend.cmd.fileWriteFailed": "Cannot write “{path}”: {error}",
  "backend.cmd.readFailed": "Cannot read “{path}”: {error}",
  "backend.cmd.readInterrupted": "Reading interrupted: {error}",
  "backend.cmd.soundTooBig":
    "“{path}” is too large for a move sound (5 MB at most).",
  "backend.cmd.playerNotFound": "Player not found (no. {id}).",
  "backend.cmd.clipboardCreateFailed":
    "Cannot create the clipboard: {error}",
  "backend.cmd.gamesReadFailed": "Cannot read the games: {error}",
  "backend.cmd.clipboardCopyFailed":
    "Cannot copy to the clipboard: {error}",
  "backend.cmd.playerNoName": "This player has no name.",
  "backend.cmd.gameNoTournament": "This game has no tournament name.",
  "backend.cmd.gameNotFound": "Game not found.",
  "backend.cmd.noGamesToSend":
    "No game to send to the clipboard.",
  "backend.cmd.clipboardPlaceFailed":
    "Cannot set up the clipboard: {error}",
  "backend.cmd.clipboardInterrupted": "Clipboard interrupted: {error}",
  "backend.cmd.indexBuildFailed":
    "Cannot build the position index: {error}",
  "backend.cmd.indexBuildInterrupted":
    "Building the position index interrupted: {error}",
  "backend.cmd.indexDeleteFailed": "Cannot delete the index: {error}",
  "backend.cmd.verifyFailed": "Cannot verify: {error}",
  "backend.cmd.verifyInterrupted": "Verification interrupted: {error}",
  "backend.cmd.searchInterrupted": "Search interrupted: {error}",
  "backend.cmd.treeInterrupted": "Tree calculation interrupted: {error}",
  "backend.cmd.replaceFailed":
    "Cannot put the new version of the database in place: {error}",
  "backend.cmd.backupFailed": "Cannot make the backup copy: {error}",
  "backend.cmd.computeInterrupted": "Calculation interrupted: {error}",
  "backend.cmd.compactFailed": "Compaction failed: {error}",
  "backend.cmd.compactInterrupted": "Compaction interrupted: {error}",
  "backend.cmd.backupInterrupted": "Backup copy interrupted: {error}",
  "backend.cmd.fileError": "“{path}”: {error}",
  "backend.cmd.restoreFailed": "Cannot restore: {error}",
  "backend.cmd.restoreInterrupted": "Restore interrupted: {error}",
  "backend.cmd.baseWindowOpen":
    "The window of the database “{name}” is open: close it first.",
  "backend.cmd.nameTaken":
    "A database or folder named “{name}” already exists in this location.",
  "backend.cmd.renameFailed":
    "Cannot rename the folder “{path}”: {error}",
  "backend.cmd.renamedNameNotSaved":
    "Folder renamed, but the name was not saved: {error}",
  "backend.cmd.renameInterrupted": "Renaming interrupted: {error}",
  "backend.cmd.engineReadInterrupted":
    "Reading the engine interrupted: {error}",
  "backend.cmd.engineStartInterrupted":
    "Starting the engine interrupted: {error}",
  "backend.cmd.engineStopInterrupted": "Stopping the engine interrupted: {error}",
  "backend.cmd.startPositionUnreadable":
    "Unreadable starting position: {error}",
  "backend.cmd.analysisSaveFailed":
    "Cannot save the analysis: {error}",
  "backend.cmd.analysisSaveInterrupted":
    "Saving the analysis interrupted: {error}",
  "backend.cmd.analysisDeleteFailed":
    "Cannot delete the analysis: {error}",
  "backend.cmd.analysisDeleteInterrupted":
    "Deleting the analysis interrupted: {error}",
  "backend.cmd.analysisReadInterrupted":
    "Reading the analysis interrupted: {error}",
  "backend.cmd.oneGameExpected": "One game expected.",
  "backend.cmd.gameUnreadable": "Unreadable game: {error}",
  "backend.cmd.estimateInterrupted": "Estimate interrupted: {error}",
  "backend.cmd.gameChanged": "The game was changed while it was being commented.",
  "backend.cmd.prepInterrupted": "Preparation interrupted: {error}",
  "backend.cmd.linkInvalid": "Unrecognised link: {url}",
  "backend.cmd.linkGameNotFound": "Game no. {id} does not exist in “{path}”.",
  "backend.cmd.reportBadName": "Invalid report name.",
  "backend.cmd.reportWriteFailed": "Unable to write the report “{path}”: {error}",
  "backend.cmd.reportOpenFailed": "The report “{path}” has been saved, but the browser could not open it: {error}",
  "backend.cmd.onlineBusy":
    "An Internet import is already running in this database.",
  "backend.cmd.onlineCancelled": "Import cancelled.",
  "backend.cmd.onlineNotFound": "Nothing at {url} (page not found).",
  "backend.cmd.onlineTooManyRequests":
    "The site still refuses the request after several minutes of waiting ({url}). Try again later.",
  "backend.cmd.onlineStatus": "The site replied with error {status} ({url}).",
  "backend.cmd.onlineTooLarge": "Response too large ({url}).",
  "backend.cmd.onlineNetwork":
    "Unable to reach the site ({url}): {error}",
  "backend.cmd.twicNothingImported":
    "No issue of The Week in Chess has been imported into this database yet.",
  "backend.cmd.twicNoPgn": "Issue {issue} of The Week in Chess contains no PGN file.",
  "backend.cmd.twicBadZip": "Issue {issue} of The Week in Chess cannot be read: {error}",
  "backend.cmd.onlinePlayerInvalidName":
    "“{name}” is not a valid username (letters, digits, _ and - only).",
  "backend.cmd.onlinePlayerNotFound": "The player “{name}” cannot be found on this site.",
  "backend.cmd.onlinePlayerNothingImported":
    "No game of “{name}” has been imported into this database yet.",
  "backend.cmd.onlinePlayerBadDate": "Invalid date: “{date}”.",
  "backend.cmd.onlinePlayerBadResponse": "Unreadable response from the site: {error}",
  "backend.cmd.printOpenFailed": "Cannot open the PDF “{path}”: {error}",
  "backend.cmd.printWriteFailed": "Cannot write the PDF “{path}”: {error}",
  "backend.cmd.printNoGames": "No games to print",
  "backend.cmd.printNotAvailable": "PDF printing is not available yet",
} as const satisfies Translation<typeof fr>;
