#include "player/VideoItem.h"

#include <QQuickWindow>
#include <QSGSimpleRectNode>
#include <QSGSimpleTextureNode>

#include "player/VideoFrameSource.h"

namespace Waves {

VideoItem::VideoItem(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemHasContents, true);
}

QObject *VideoItem::source() const
{
    return m_source;
}

void VideoItem::setSource(QObject *source)
{
    auto *s = qobject_cast<VideoFrameSource *>(source);
    if (s == m_source)
        return;
    if (m_source)
        disconnect(m_source, nullptr, this, nullptr);
    m_source = s;
    if (m_source)
        connect(m_source, &VideoFrameSource::frameReady, this, &QQuickItem::update);
    emit sourceChanged();
    update();
}

void VideoItem::setFill(bool fill)
{
    if (m_fill == fill)
        return;
    m_fill = fill;
    emit fillChanged();
    update();
}

QSGNode *VideoItem::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *)
{
    const QImage frame = m_source ? m_source->latestFrame() : QImage();

    // Root: a black rectangle; child: the frame texture.
    auto *root = static_cast<QSGSimpleRectNode *>(oldNode);
    if (!root) {
        root = new QSGSimpleRectNode;
        root->setColor(Qt::black);
    }
    root->setRect(boundingRect());

    auto *texNode = static_cast<QSGSimpleTextureNode *>(root->firstChild());
    if (frame.isNull() || width() <= 0 || height() <= 0) {
        if (texNode) {
            root->removeChildNode(texNode);
            delete texNode;
        }
        return root;
    }

    if (!texNode) {
        texNode = new QSGSimpleTextureNode;
        texNode->setOwnsTexture(true);
        texNode->setFiltering(QSGTexture::Linear);
        root->appendChildNode(texNode);
    }
    texNode->setTexture(window()->createTextureFromImage(frame));

    const QSizeF frameSize = frame.size();
    const QSizeF box = size();
    QSizeF target = frameSize.scaled(box, m_fill ? Qt::KeepAspectRatioByExpanding : Qt::KeepAspectRatio);
    QRectF rect((box.width() - target.width()) / 2, (box.height() - target.height()) / 2, target.width(), target.height());
    if (m_fill) {
        // Crop the part of the frame that falls outside the item.
        const QRectF visible = rect.intersected(boundingRect());
        const qreal sx = frameSize.width() / rect.width();
        const qreal sy = frameSize.height() / rect.height();
        texNode->setSourceRect(QRectF((visible.x() - rect.x()) * sx, (visible.y() - rect.y()) * sy,
                                      visible.width() * sx, visible.height() * sy));
        rect = visible;
    } else {
        texNode->setSourceRect(QRectF(QPointF(0, 0), frameSize));
    }
    texNode->setRect(rect);
    return root;
}

} // namespace Waves
