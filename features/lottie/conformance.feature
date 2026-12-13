# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/ (the format, and its JSON schema)
#   https://github.com/LottieFiles/test-files (files with After Effects' own pictures)
#   https://github.com/airbnb/lottie-web (the reference renderer for files without them)
#   https://github.com/LottieFiles/dotlottie-rs (ThorVG, where lottie-web cannot draw a file)
#   docs/ARCHITECTURE.md section 7.7 (Lottie) and section 18 (behaviour first)
#   features/tooling/fuzz.feature (the known list a run is held against)
# The gate is Ljós's own tool: Qt has nothing to compare it with. Its oracle is
# a picture per checked frame, drawn by After Effects, lottie-web or ThorVG,
# never their code. Here the pictures are made by the scenario: a 10 by 10 animation whose
# red square fills the top left quarter, against four-coloured pictures. The
# corpus the gate runs on in CI (crates/ljos_lottie_conformance/corpus, its
# README.md) holds LottieFiles' test files, Skia's skottie files, the Lottie
# Animation Community's examples and tests, lottie-web's test animations and
# dotlottie-rs's sample animations.

@ljos-only @headless
Feature: The Lottie conformance gate
  `ljos-lottie-conformance check <corpus>` draws every Lottie file under the
  corpus at each frame a reference picture is kept of (`name-NN.png` beside
  `name.json`, `NN` the file's own frame number), scores each against its
  reference as the gallery scores pictures (at least 0.9 of the content must
  match, and no more than 3 differing pixels may touch, so a small part drawn
  wrong in a big shape still fails), and says per format feature how many of
  the files that use it are drawn right. `known.txt` beside the files
  lists those known to be drawn wrong, and why. The run fails on a failure the
  list does not name, on a listed file that is now drawn right, and on a listed
  file that is gone, so the list shrinks only on purpose. `--update` rewrites
  it and keeps the reasons already written.

  A corpus can hold several sources, a directory each. A directory's own
  `known.txt` and `tolerances.txt` name the files under it, so work on one
  source never touches another's lists. `--known <file>` stands for every
  list at once. `--report <file>` writes, under the totals, one line per file:
  passed or failed, its worst score and why.

  Background:
    Given the file "corpus/square.json":
      """
      {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
        {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
          {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
          {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
      """

  Rule: A file is checked at every frame it has a picture of

    Scenario: A file drawn like its picture passes
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 0
      And the command's output mentions "Lottie conformance: 1 files, 1 drawn right, 0 known failures, 0 new, 0 fixed"
      And the command's output mentions "| rectangle | 1 | 1 | 0 | 0 | 0 |"
      And the command's output mentions "| fill | 1 | 1 | 0 | 0 | 0 |"

    Scenario: A file drawn unlike its picture is a new failure, named with its score
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "1 files, 0 drawn right, 0 known failures, 1 new, 0 fixed"
      And the command's output mentions "| rectangle | 1 | 0 | 0 | 1 | 0 |"
      And the command's output mentions "- square.json: score 0.000 at frame 0"

    Scenario: A part drawn wrong fails though enough of the picture matches
      Given a 40 by 40 image file "corpus/square-00.png" of tiles "#ff0000, #ff0000, #ffffff, #ffffff / #ff0000, #ffffff, #ffffff, #ffffff / #ffffff, #ffffff, #ffffff, #ffffff / #ffffff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/tolerances.txt":
        """
        square.json 0.7
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "- square.json: 100 differing pixels together at frame 0 (score 0.750)"

    Scenario: The worst frame is the one named
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And a 10 by 10 image file "corpus/square-12.png" of quadrants "#ffffff, #ffffff, #ffffff, #ff0000"
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "- square.json: score 0.000 at frame 12"

    Scenario: A failure is shown as the picture, Ljós's drawing and where they differ
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      When the author runs "ljos-lottie-conformance check corpus --pictures out"
      Then the picture "out/square.png" is 728 by 240 pixels
      And the pixel at 10, 10 of the picture "out/square.png" is "#0000ff"
      And the pixel at 254, 10 of the picture "out/square.png" is "#ff0000"
      And the pixel at 200, 200 of the picture "out/square.png" is "#ffffff"

    Scenario: A file without a picture fails
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "- square.json: no reference pictures"

    Scenario: A file that does not load fails
      Given the file "corpus/broken.json":
        """
        {"layers": []}
        """
      And a 10 by 10 image file "corpus/broken-00.png" filled with "#ffffff"
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "- broken.json: does not load: not a Lottie animation"

    Scenario: A file's own tolerance lets a near miss pass
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/tolerances.txt":
        """
        # name  the least share of matching content pixels, and the most
        # differing pixels that may touch
        square.json 0.0 25
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 0
      And the command's output mentions "1 files, 1 drawn right"

  Rule: The known failures are the baseline

    Scenario: A known failure is reported and does not fail the run
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/known.txt":
        """
        square.json fill: planted, the picture is blue
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 drawn right, 1 known failures, 0 new, 0 fixed"
      And the command's output mentions "- square.json: fill: planted, the picture is blue (now 0.000 at frame 0)"

    Scenario: A known failure that is now drawn right fails until its line goes
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/known.txt":
        """
        square.json fill: planted, the picture is blue
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "1 drawn right, 0 known failures, 0 new, 1 fixed"
      And the command's output mentions "Drawn right but listed as known"

    Scenario: A listed file that is gone fails
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/known.txt":
        """
        gone.json masks: inverted
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "1 listed but gone"
      And the command's output mentions "- gone.json"

    Scenario: Updating writes the failures and keeps the reasons written
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/circle.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "el", "p": {"a": 0, "k": [5, 5]}, "s": {"a": 0, "k": [10, 10]}}]}]}
        """
      And the file "corpus/known.txt":
        """
        circle.json ellipse: planted
        gone.json masks: inverted
        """
      When the author runs "ljos-lottie-conformance check corpus --update"
      Then the command exits with status 0
      And the command's output mentions "Wrote the baseline: 2 known failures."
      And the file "corpus/known.txt" mentions "circle.json ellipse: planted"
      And the file "corpus/known.txt" mentions "square.json score 0.000 at frame 0"

  Rule: Each source of a corpus keeps its own lists

    Scenario: A directory's known failures name the files under it
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/square.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
            {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
        """
      And a 10 by 10 image file "corpus/web/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/known.txt":
        """
        square.json fill: planted, the picture is blue
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 0
      And the command's output mentions "2 files, 1 drawn right, 1 known failures, 0 new, 0 fixed"
      And the command's output mentions "| . | 1 | 1 | 0 | 0 | 0 |"
      And the command's output mentions "| web | 1 | 0 | 1 | 0 | 0 |"
      And the command's output mentions "- web/square.json: fill: planted, the picture is blue (now 0.000 at frame 0)"

    Scenario: A file another directory's list names is still a new failure
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/known.txt":
        """
        square.json fill: planted, the picture is blue
        """
      And the file "corpus/web/square.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
            {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
        """
      And a 10 by 10 image file "corpus/web/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "2 files, 0 drawn right, 1 known failures, 1 new, 0 fixed"
      And the command's output mentions "- web/square.json: score 0.000 at frame 0"

    Scenario: A file of a directory with a list that no longer names it fails when it is drawn right
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/square.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
            {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
        """
      And a 10 by 10 image file "corpus/web/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/known.txt":
        """
        square.json fill: planted, the picture is blue
        gone.json masks: inverted
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "2 drawn right, 0 known failures, 0 new, 1 fixed, 1 listed but gone"
      And the command's output mentions "- web/gone.json"

    Scenario: Updating writes each failure to its own directory's list, grouped by cause
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/square.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
            {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
        """
      And a 10 by 10 image file "corpus/web/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/circle.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "el", "p": {"a": 0, "k": [5, 5]}, "s": {"a": 0, "k": [10, 10]}}]}]}
        """
      And the file "corpus/web/known.txt":
        """
        circle.json ellipse: planted
        """
      When the author runs "ljos-lottie-conformance check corpus --update"
      Then the command exits with status 0
      And the command's output mentions "Wrote the baseline: 2 known failures."
      And the file "corpus/web/known.txt" mentions "# ellipse"
      And the file "corpus/web/known.txt" mentions "circle.json ellipse: planted"
      And the file "corpus/web/known.txt" mentions "square.json score 0.000 at frame 0"

    Scenario: A list given on the command line stands for every list
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/square.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
            {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
        """
      And a 10 by 10 image file "corpus/web/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/known.txt":
        """
        square.json fill: planted, the picture is blue
        """
      And the file "none.txt":
        """
        # nothing is known
        """
      When the author runs "ljos-lottie-conformance check corpus --known none.txt"
      Then the command exits with status 1
      And the command's output mentions "2 files, 1 drawn right, 0 known failures, 1 new, 0 fixed"

    Scenario: A directory's tolerances apply to the files under it
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/square.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
            {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
        """
      And a 10 by 10 image file "corpus/web/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/tolerances.txt":
        """
        # planted: the picture is blue
        square.json 0.0 25
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 0
      And the command's output mentions "2 files, 2 drawn right"

  Rule: The report names every file

    Scenario: The report gives each file's verdict and worst score under the tolerance it was held to
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/square.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "rc", "p": {"a": 0, "k": [2.5, 2.5]}, "s": {"a": 0, "k": [5, 5]}, "r": {"a": 0, "k": 0}},
            {"ty": "fl", "c": {"a": 0, "k": [1, 0, 0, 1]}, "o": {"a": 0, "k": 100}}]}]}
        """
      And a 10 by 10 image file "corpus/web/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/web/circle.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "el", "p": {"a": 0, "k": [5, 5]}, "s": {"a": 0, "k": [10, 10]}}]}]}
        """
      And the file "corpus/web/known.txt":
        """
        circle.json no-reference: planted, nothing draws it
        """
      When the author runs "ljos-lottie-conformance check corpus --report report.md"
      Then the command exits with status 1
      And the command's output mentions "Tolerance: a frame passes when at least 0.9 of its content pixels match its picture and no more than 3 differing pixels touch"
      And the command's output does not mention "| square.json | pass |"
      And the file "report.md" mentions "Tolerance: a frame passes when at least 0.9 of its content pixels match"
      And the file "report.md" mentions "| square.json | pass | 1.000 at frame 0 | |"
      And the file "report.md" mentions "| web/square.json | fail, new | 0.000 at frame 0 | score 0.000 at frame 0 |"
      And the file "report.md" mentions "| web/circle.json | fail, known | | no-reference: planted, nothing draws it |"

  Rule: What the schema says of a file counts

    Scenario: A file the schema finds invalid fails
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/schema.txt":
        """
        square.json invalid /layers/0/ks: 'a' is a required property
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "- square.json: schema: /layers/0/ks: 'a' is a required property"

    Scenario: Once there is a schema list, a file it does not name fails
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/schema.txt":
        """
        other.json valid
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "- square.json: not in schema.txt"

    Scenario: A file known only for its schema fails when it is drawn wrong too
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#0000ff, #ffffff, #ffffff, #ffffff"
      And the file "corpus/schema.txt":
        """
        square.json invalid /layers/0/ks: 'a' is a required property
        """
      And the file "corpus/known.txt":
        """
        square.json schema: /layers/0/ks: 'a' is a required property
        """
      When the author runs "ljos-lottie-conformance check corpus"
      Then the command exits with status 1
      And the command's output mentions "0 known failures, 1 new"
      And the command's output mentions "- square.json: score 0.000 at frame 0"

  Rule: A run can be limited to one feature

    Scenario: Only the files that use the feature are checked
      Given a 10 by 10 image file "corpus/square-00.png" of quadrants "#ff0000, #ffffff, #ffffff, #ffffff"
      And the file "corpus/circle.json":
        """
        {"v": "5.7.0", "fr": 30, "ip": 0, "op": 30, "w": 10, "h": 10, "layers": [
          {"ty": 4, "ip": 0, "op": 30, "st": 0, "ks": {}, "shapes": [
            {"ty": "el", "p": {"a": 0, "k": [5, 5]}, "s": {"a": 0, "k": [10, 10]}}]}]}
        """
      When the author runs "ljos-lottie-conformance check corpus --feature rectangle"
      Then the command exits with status 0
      And the command's output mentions "Lottie conformance: 1 files, 1 drawn right"
      And the command's output does not mention "circle.json"

    Scenario: A feature the gate does not know is refused
      When the author runs "ljos-lottie-conformance check corpus --feature sparkles"
      Then the command exits with status 2
      And the command's output mentions "no feature is called"
      And the command's output mentions "sparkles"
