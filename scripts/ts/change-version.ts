/*
 * Copyright (c) 2026-2027. caoccao.com Sam Cao
 * All rights reserved.

 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at

 * http://www.apache.org/licenses/LICENSE-2.0

 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

import * as fs from "https://deno.land/std@0.224.0/fs/mod.ts";
import * as path from "https://deno.land/std@0.224.0/path/mod.ts";

class ChangeVersion {
  private productionVersion: string;
  private rootDirPath: string;
  private snapshotVersion: string;

  constructor(productionVersion: string, snapshotVersion: string) {
    this.productionVersion = productionVersion;
    this.snapshotVersion = snapshotVersion;
    this.rootDirPath = path.join(
      path.dirname(path.fromFileUrl(import.meta.url)),
      "../../"
    );
  }

  private _change(
    filePath: string,
    patterns: Array<RegExp>,
    isSnapshot = true
  ) {
    const sourceFilePath = path.join(this.rootDirPath, filePath);
    if (fs.existsSync(sourceFilePath)) {
      console.info(`Processing ${sourceFilePath}.`);
    } else {
      console.error(`%c${sourceFilePath} is not found.`, "color: red");
      return;
    }
    const newVersion = isSnapshot
      ? this.snapshotVersion
      : this.productionVersion;
    const positionGroups: Array<{ start: number; end: number }> = [];
    const currentContent = Deno.readTextFileSync(sourceFilePath);
    patterns.map((pattern) => {
      [...currentContent.matchAll(pattern)].map((match) => {
        const matchedString = match[0];
        const currentVersion = match.groups!["version"];
        if (newVersion === currentVersion) {
          console.warn(`%c  Ignored ${matchedString}`, "color: yellow");
        } else {
          console.info(`  ${matchedString} => ${newVersion}`);
          const start = match.index + matchedString.indexOf(currentVersion);
          const end = start + currentVersion.length;
          positionGroups.push({ start: start, end: end });
        }
      });
    });
    if (positionGroups.length > 0) {
      let newContent = "";
      let lastEnd = 0;
      positionGroups.sort((pg1, pg2) => pg1.start - pg2.start);
      positionGroups.map((positionGroup) => {
        if (positionGroup.start > lastEnd) {
          newContent += currentContent.substring(lastEnd, positionGroup.start);
        }
        newContent += newVersion;
        lastEnd = positionGroup.end;
      });
      if (lastEnd < currentContent.length) {
        newContent += currentContent.substring(lastEnd, currentContent.length);
      }
      if (newContent !== currentContent) {
        Deno.writeTextFileSync(sourceFilePath, newContent);
      }
    }
  }

  /**
   * Warns when the release notes have no section for the new version yet.
   */
  private _checkReleaseNotes(isSnapshot = true) {
    const filePath = path.join(this.rootDirPath, "docs/release_notes.md");
    const version = isSnapshot ? this.snapshotVersion : this.productionVersion;
    const heading = new RegExp(`^## ${version.replaceAll(".", "\\.")}\\s*$`, "m");
    if (heading.test(Deno.readTextFileSync(filePath))) {
      console.info(`docs/release_notes.md has a section for ${version}.`);
    } else {
      console.warn(
        `%cdocs/release_notes.md has no "## ${version}" section yet.`,
        "color: yellow"
      );
    }
  }

  /**
   * Records the new workspace versions in Cargo.lock.
   */
  private _updateCargoLock() {
    console.info("Running cargo update -w.");
    const { code, stderr } = new Deno.Command("cargo", {
      args: ["update", "-w"],
      cwd: this.rootDirPath,
    }).outputSync();
    if (code !== 0) {
      console.error(
        `%ccargo update -w failed: ${new TextDecoder().decode(stderr)}`,
        "color: red"
      );
    }
  }

  change() {
    this._change(".github/workflows/linux_build.yml", [
      /^\s*BATCH_MKV_EXTRACT_VERSION:\s*(?<version>\d+\.\d+\.\d+)/gim,
    ]);
    this._change(".github/workflows/macos_build.yml", [
      /^\s*BATCH_MKV_EXTRACT_VERSION:\s*(?<version>\d+\.\d+\.\d+)/gim,
    ]);
    this._change(".github/workflows/windows_build.yml", [
      /^\s*BATCH_MKV_EXTRACT_VERSION:\s*(?<version>\d+\.\d+\.\d+)/gim,
    ]);
    this._change("crates/bme-app/Cargo.toml", [
      /^version\s*=\s*"(?<version>\d+\.\d+\.\d+)"/gim,
    ]);
    this._change("crates/bme-core/Cargo.toml", [
      /^version\s*=\s*"(?<version>\d+\.\d+\.\d+)"/gim,
    ]);
    this._change("crates/bme-platform/Cargo.toml", [
      /^version\s*=\s*"(?<version>\d+\.\d+\.\d+)"/gim,
    ]);
    this._change("crates/bme-app/packaging/macos/Info.plist", [
      /<key>CFBundleVersion<\/key>\s*<string>(?<version>\d+\.\d+\.\d+)<\/string>/gim,
    ]);
    this._updateCargoLock();
    this._checkReleaseNotes();
  }
}

const changeVersion = new ChangeVersion("0.3.0", "1.0.0");
changeVersion.change();
