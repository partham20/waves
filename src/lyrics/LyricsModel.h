#pragma once

#include <QAbstractListModel>
#include <QFutureWatcher>
#include <QList>

#include "lyrics/LrcParser.h"

namespace Waves {

// Lyrics for the current track. Looks for "<song name>.lrc" next to the
// file first (synced), then falls back to plain lyrics in the tags.
class LyricsModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(bool available READ available NOTIFY lyricsChanged)
    Q_PROPERTY(bool synced READ synced NOTIFY lyricsChanged)
    Q_PROPERTY(QString source READ source NOTIFY lyricsChanged)
    Q_PROPERTY(QString plainText READ plainText NOTIFY lyricsChanged)
    Q_PROPERTY(int currentIndex READ currentIndex NOTIFY currentIndexChanged)
    Q_PROPERTY(qint64 userOffsetMs READ userOffsetMs WRITE setUserOffsetMs NOTIFY userOffsetChanged)

public:
    enum Roles { TextRole = Qt::UserRole + 1, TimeRole };

    explicit LyricsModel(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    bool available() const { return synced() || !m_plainText.isEmpty(); }
    bool synced() const { return !m_lines.isEmpty(); }
    QString source() const { return m_source; }
    QString plainText() const { return m_plainText; }
    int currentIndex() const { return m_currentIndex; }
    qint64 userOffsetMs() const { return m_userOffsetMs; }
    void setUserOffsetMs(qint64 ms);

    // Finds a sidecar .lrc for an audio file, matching the name case-insensitively.
    static QString findLrcFile(const QString &audioPath);

    Q_INVOKABLE qint64 timeAt(int row) const;

public slots:
    void loadForTrack(const QString &audioPath);
    void setPosition(qint64 ms);
    void clear();

signals:
    void lyricsChanged();
    void currentIndexChanged();
    void userOffsetChanged();

private:
    struct Loaded
    {
        QString path;
        QList<LyricLine> lines;
        QString plainText;
        QString source;
    };
    static Loaded load(const QString &audioPath);
    void apply(const Loaded &loaded);
    void updateIndex();

    QList<LyricLine> m_lines;
    QString m_plainText;
    QString m_source;
    QString m_path;
    qint64 m_positionMs = 0;
    qint64 m_userOffsetMs = 0;
    int m_currentIndex = -1;
    QFutureWatcher<Loaded> m_watcher;
};

} // namespace Waves
