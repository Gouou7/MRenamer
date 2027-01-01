# Variables and Templates

[Back to README](../README.en.md) · [Usage Guide](usage.en.md) · [Development and Build](development.en.md) | [简体中文](variables.md)

Variable templates are available in the **Text** field of **Add and pad** and the **Replace with** field of **Replace**.

## Syntax and Interactions

- Use `<Variable>` or `<Variable:Param>` syntax, such as `<Date>_<Parent:2>_<Stem>`, `<Modified:YYYYMMDD>`, or `<Track:2>`.
- Variable names are case-insensitive. Write `<<` and `>>` to output literal angle brackets.
- Typing `<` triggers live autocomplete. Template inputs provide syntax highlighting, real-time validation, common date format presets, and a live sample preview based on the selected file.
- Right-click an input to choose **Insert variable**, click the browse-variables icon, or open **Edit → Available variables** to search, filter by category, and click to insert.

## Available Variables

### Date and Time

| Variable     | Description                              | Parameter / Default Format                 | Example               |
| ------------ | ---------------------------------------- | ------------------------------------------ | --------------------- |
| `<Date>`     | Current date in `YYYY-MM-DD` format      | None                                       | `2000-01-01`          |
| `<Time>`     | Current time in `HH-mm-ss` format        | None                                       | `00-00-00`            |
| `<DateTime>` | Current date and time joined with `_`    | None                                       | `2000-01-01_00-00-00` |
| `<Year>`     | Current year with four digits            | None                                       | `2000`                |
| `<Month>`    | Current month with two digits            | None                                       | `01`                  |
| `<Day>`      | Current day of the month with two digits | None                                       | `01`                  |
| `<Now>`      | Current local time                       | Date format, default `YYYY-MM-DD_HH-mm-ss` | `2000-01-01_00-00-00` |

### Names

`Name`, `Stem`, and `Ext` read the original item name; `CName`, `CStem`, and `CExt` read the name immediately before the current rule runs (including changes from preceding rules).

| Variable  | Description                                                                         | Example         |
| --------- | ----------------------------------------------------------------------------------- | --------------- |
| `<Name>`  | Original item name including its extension                                          | `report.tar.gz` |
| `<Stem>`  | Original name without its last extension (folders use the full name)                | `report.tar`    |
| `<Ext>`   | Last original extension without the dot (empty for folders and extensionless names) | `gz`            |
| `<CName>` | Current full name                                                                   | `REPORT.tar.gz` |
| `<CStem>` | Current base name                                                                   | `REPORT.tar`    |
| `<CExt>`  | Current extension                                                                   | `gz`            |

### Parent Folders

| Variable   | Description                               | Parameter / Default                    | Example  |
| ---------- | ----------------------------------------- | -------------------------------------- | -------- |
| `<Parent>` | Parent folder name from the original path | Depth, default `1` (e.g. `<Parent:2>`) | `photos` |

### File Times

| Variable     | Description                      | Parameter / Default Format        | Example      |
| ------------ | -------------------------------- | --------------------------------- | ------------ |
| `<Created>`  | File or folder creation time     | Date format, default `YYYY-MM-DD` | `2000-01-01` |
| `<Modified>` | File or folder modification time | Date format, default `YYYY-MM-DD` | `2000-01-01` |

### Photo and Video

| Variable            | Description                                                                               | Parameter / Default Format        | Example               |
| ------------------- | ----------------------------------------------------------------------------------------- | --------------------------------- | --------------------- |
| `<Taken>`           | Photo EXIF or video container capture time                                                | Date format, default `YYYY-MM-DD` | `2024-07-15`          |
| `<TakenOrModified>` | Uses capture time when available, falling back to modification time with a preview notice | Date format, default `YYYY-MM-DD` | `2024-07-15`          |
| `<Camera>`          | Device make and model from photo or video metadata                                        | None                              | `Apple iPhone 15 Pro` |
| `<Width>`           | Photo or video width in pixels                                                            | None                              | `4032`                |
| `<Height>`          | Photo or video height in pixels                                                           | None                              | `3024`                |
| `<Duration>`        | Video or audio duration formatted as `mm-ss` or `HH-mm-ss`                                | None                              | `03-45`               |

### Audio

| Variable        | Description                  | Parameter / Default             | Example       |
| --------------- | ---------------------------- | ------------------------------- | ------------- |
| `<Title>`       | Track title from audio tags  | None                            | `Yesterday`   |
| `<Artist>`      | Artist name from audio tags  | None                            | `The Beatles` |
| `<Album>`       | Album name from audio tags   | None                            | `Help!`       |
| `<AlbumArtist>` | Album artist from audio tags | None                            | `The Beatles` |
| `<Genre>`       | Genre from audio tags        | None                            | `Rock`        |
| `<Track>`       | Audio track number           | Zero-padding width, default `2` | `03`          |
| `<Disc>`        | Audio disc number            | Zero-padding width, default `1` | `1`           |
| `<ReleaseYear>` | Release year from audio tags | None                            | `1965`        |

## Date Format Placeholders

Date format parameters are parsed using longest-match precedence; all other characters are preserved literally:

| Placeholder   | Meaning                                      | Example       |
| ------------- | -------------------------------------------- | ------------- |
| `YYYY` / `YY` | Year (4 digits / 2 digits)                   | `2026` / `26` |
| `MM` / `M`    | Month (zero-padded / unpadded)               | `01` / `1`    |
| `DD` / `D`    | Day (zero-padded / unpadded)                 | `05` / `5`    |
| `HH` / `H`    | Hour, 24-hour clock (zero-padded / unpadded) | `09` / `9`    |
| `mm` / `m`    | Minute (zero-padded / unpadded)              | `03` / `3`    |
| `ss` / `s`    | Second (zero-padded / unpadded)              | `07` / `7`    |

## Time Zones, Fallbacks, and Error Handling

- **Local time zone and snapshot consistency**: Dates and times use the local time zone, are captured once when generating a preview, and are reused during execution.
- **MP4 video times**: MP4 `mvhd` creation times are converted from UTC to local time by default (`0` is treated as no capture time). If a camera or phone records video creation time in local time, enable **Interpret video time as local** under **Settings → Media**. QuickTime MOV files with explicit time zones are unaffected.
- **Capture time fallback**: `<TakenOrModified>` falls back to the file modification time when capture time is unavailable and displays a notice in the preview.
- **Character sanitization and compatibility**: Illegal filename characters in metadata are automatically replaced with `_`. Legacy variable names (such as `ParentDir2`, `CreatedDate`, and `ModifiedDateTime`) remain supported.
- **Missing data handling**: If the requested parent folder depth does not exist or required metadata is unavailable, the affected item is marked with an error. Fix the rule or uncheck the item before renaming.
