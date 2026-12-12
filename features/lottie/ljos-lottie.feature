# Sources:
#   docs/DIALECT.md (Ljós's own API: §4.1 the modules)
#   https://doc.qt.io/qt-6/qml-qt-labs-lottieqt-lottieanimation.html
# Ljos.Lottie is Ljós's own module, so the scenario is Ljós's alone; what
# the animation does is lottie-animation.feature's, verified on Qt.

@ljos-only
Feature: Ljós's own module has LottieAnimation
  A file in Ljós's API imports LottieAnimation from Ljos.Lottie, beside
  Ljos.Ui: Qt.labs.lottieqt's LottieAnimation, under the same name.

  Scenario: A file in Ljós's API loads a Lottie file from Ljos.Lottie
    Given the text file "blink.json":
      """
      {"v":"5.7.0","fr":20,"ip":0,"op":10,"w":40,"h":30,
       "layers":[{"ty":1,"sc":"#ffffff","sw":40,"sh":30,"ip":0,"op":10,"st":0,"ks":{}}]}
      """
    And the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Lottie
      Item {
        width: 40; height: 30
        LottieAnimation { objectName: "anim"; source: "blink.json"; autoPlay: false }
      }
      """
    Then the property "status" of "anim" is 2
    And the property "frameRate" of "anim" is 20
