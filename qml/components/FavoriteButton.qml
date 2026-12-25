import QtQuick 2.0
import Sailfish.Silica 1.0

BackgroundItem {
    id: root

    property bool favorite: false

    width: Theme.itemSizeMedium
    height: Theme.itemSizeMedium

    Label {
        anchors.centerIn: parent
        text: root.favorite ? "★" : "☆"
        font.pixelSize: Theme.fontSizeLarge
        color: root.favorite
               ? Theme.highlightColor
               : (root.highlighted ? Theme.highlightColor : Theme.primaryColor)
    }

    Accessible.name: root.favorite
                     ? qsTr("Remove from favorites")
                     : qsTr("Add to favorites")
}
