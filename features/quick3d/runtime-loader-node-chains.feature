# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick3d-runtimeloader.html
#   https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html
# What Qt does with a file whose nodes loop is not documented: the glTF
# specification only says that the nodes form disjoint trees. The rules
# here are Ljós's.

@ljos-only
Feature: A glTF file's nodes are checked in one pass however deep they go
  glTF requires each node to have one parent at most and none to be its
  own ancestor; a loader that placed a file breaking either rule would
  place its nodes for ever. So a RuntimeLoader refuses such a file with an
  error that names the node. Checking every node by walking up to its
  root costs a chain of N nodes N² / 2 steps: a file of a few megabytes
  would hold the loader's thread for hours (#1493). One pass that stops
  where an earlier walk has already been costs N.

  Rule: Nodes that are their own ancestors are refused, however long the chain under them

    Scenario Outline: A chain of <nodes> nodes that loops is an error that names the loop
      Given a glTF file "looped.gltf" of a chain of <nodes> nodes that loops
      And the QML:
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.AssetUtils
        View3D {
          objectName: "view"; width: 100; height: 100
          property bool says: loader.errorString.indexOf("node <named> is its own ancestor") >= 0
          RuntimeLoader { id: loader; objectName: "loader"; source: "looped.gltf" }
        }
        """
      Then the property "status" of "loader" becomes 2 within 5000 milliseconds
      And the property "says" of "view" is true
      # The wait above is the application's time, which stands still while
      # the loader works; the machine's is what a walk that grows out of
      # hand spends (over a minute for the long chain, against 2 s).
      And the scenario has taken less than 30 seconds of real time

      Examples:
        | nodes  | named |
        | 2      | 0     |
        | 100000 | 99998 |
