#pragma once

#include <QPointer>
#include <QQuickItem>

namespace Waves {

class VideoFrameSource;

// Draws the latest video frame, letterboxed to keep its aspect ratio.
class VideoItem : public QQuickItem
{
    Q_OBJECT
    Q_PROPERTY(QObject *source READ source WRITE setSource NOTIFY sourceChanged)
    Q_PROPERTY(bool fill READ fill WRITE setFill NOTIFY fillChanged)

public:
    explicit VideoItem(QQuickItem *parent = nullptr);

    QObject *source() const;
    void setSource(QObject *source);
    bool fill() const { return m_fill; }
    void setFill(bool fill);

signals:
    void sourceChanged();
    void fillChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *) override;

private:
    QPointer<VideoFrameSource> m_source;
    bool m_fill = false; // crop to fill instead of letterboxing
};

} // namespace Waves
