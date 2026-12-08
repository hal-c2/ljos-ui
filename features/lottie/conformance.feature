# Sources:
#   https://lottie.github.io/lottie-spec/1.0.1/ (the format, and its JSON schema)
#   https://github.com/LottieFiles/test-files (files with After Effects' own pictures)
#   https://github.com/LottieFiles/dotlottie-rs (ThorVG, the reference for files without them)
#   docs/ARCHITECTURE.md section 7.7 (Lottie) and section 18 (behaviour first)
#   features/tooling/fuzz.feature (the known list a run is held against)
# The gate is Ljós's own tool: Qt has nothing to compare it with. Its oracle is
# a picture per checked frame, drawn by After Effects or ThorVG, never their
# code. Here the pictures are made by the scenario: a 10 by 10 animation whose
# red square fills the top left quarter, against four-coloured pictures.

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
