#pragma once

#include <QHash>
#include <QObject>
#include <QStringList>

#include <atomic>

namespace Waves {

// Walks music folders and keeps the library database in step with them.
// Lives on a worker thread; talk to it through queued signals/slots.
class Scanner : public QObject
{
    Q_OBJECT
public:
    Scanner(QString dbPath, QString coverDir, QObject *parent = nullptr);

    void cancel() { m_cancel = true; }

public slots:
    void scan(const QStringList &folders);

signals:
    void started();
    void progress(int filesSeen, int filesUpdated);
    void finished(int totalTracks, int added, int updated, int removed);
    void failed(const QString &message);

private:
    QString cacheCover(const QString &trackPath, const QString &album, const QString &albumArtist);

    QString m_dbPath;
    QString m_coverDir;
    QHash<QString, QString> m_coverByKey;
    std::atomic_bool m_cancel{false};
};

} // namespace Waves
